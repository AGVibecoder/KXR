//! Shared Easy and Advanced catalog. Both menus edit the same session.
use super::*;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Easy {
    pages: Vec<(String, Vec<Row>)>,
    split: usize,
    pub(super) advanced: bool,
    positions: [(usize, usize); 2],
    page: usize,
    row: usize,
    edit: Option<usize>,
    message: Option<(&'static str, bool)>,
    changes: BTreeMap<String, String>,
    rules: Vec<[String; 6]>,
    inherited: BTreeMap<String, String>,
}

struct Row {
    help: String,
    default: String,
    key: String,
    label: String,
    target: String,
    value: String,
    choices: Vec<(String, String)>,
}

impl Row {
    fn index(&self) -> usize {
        self.choices
            .iter()
            .position(|(v, _)| v == &self.value)
            .unwrap_or(0)
    }
}

fn cycle(i: usize, n: usize, backwards: bool) -> usize {
    if backwards {
        (i + n - 1) % n
    } else {
        (i + 1) % n
    }
}

impl Easy {
    fn range(&self) -> std::ops::Range<usize> {
        if self.advanced {
            self.split..self.pages.len()
        } else {
            0..self.split
        }
    }

    pub(super) fn select(&mut self, advanced: bool) {
        self.cancel();
        self.positions[self.advanced as usize] = (self.page, self.row);
        self.advanced = advanced;
        let (page, row) = self.positions[advanced as usize];
        (self.page, self.row) = if self.range().contains(&page) {
            (page, row)
        } else {
            (self.range().start, 0)
        };
    }

    pub(super) fn sync_first_person(&mut self, value: Pick) {
        self.update(
            "first_person",
            match value {
                Some(0) => "off",
                Some(_) => "on",
                None => "@default",
            },
        );
    }

    pub(super) fn cancel(&mut self) {
        self.message = None;
        self.edit = None;
    }

    pub(super) fn load(s: &State) -> Self {
        if s.path.file_name().is_none() {
            return Self::default();
        }
        let path = s.path.with_file_name("kxr-easy.tsv");
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| Self::parse(&t))
            .unwrap_or_default()
    }

    fn parse(text: &str) -> Option<Self> {
        let mut lines = text.trim_start_matches('\u{feff}').lines();
        if text.len() > 262144 || lines.next()? != "KXR-EASY-1" {
            return None;
        }
        let mut out = Self::default();
        for line in lines {
            let cols: Vec<_> = line.split('\t').collect();
            match cols.as_slice() {
                [
                    "rule",
                    action,
                    condition,
                    values,
                    field,
                    conflicts,
                    replacement,
                ] => {
                    out.rules.push(
                        [
                            *action,
                            *condition,
                            *values,
                            *field,
                            *conflicts,
                            *replacement,
                        ]
                        .map(String::from),
                    );
                }
                ["inherit", key, value] => {
                    out.inherited.insert(key.to_string(), value.to_string());
                }
                ["advanced"] if out.split == 0 && !out.pages.is_empty() => {
                    out.split = out.pages.len()
                }
                ["section", title] => out.pages.push((title.to_string(), Vec::new())),
                ["about", help, default] => {
                    let row = out.pages.last_mut()?.1.last_mut()?;
                    row.help = help.to_string();
                    row.default = default.to_string();
                }
                ["row", key, label, target, value] => {
                    let rows = &mut out.pages.last_mut()?.1;
                    rows.push(Row {
                        help: String::new(),
                        default: String::new(),
                        key: key.to_string(),
                        label: label.to_string(),
                        target: target.to_string(),
                        value: value.to_string(),
                        choices: Vec::new(),
                    });
                }
                ["choice", value, label] => {
                    out.pages
                        .last_mut()?
                        .1
                        .last_mut()?
                        .choices
                        .push((value.to_string(), label.to_string()));
                }
                _ => return None,
            }
        }
        if out.pages.iter().any(|(_, rows)| {
            rows.is_empty()
                || rows
                    .iter()
                    .any(|r| r.target != "!" && !r.choices.iter().any(|(v, _)| v == &r.value))
        }) {
            return None;
        }
        if out.split == 0 {
            out.split = out.pages.len();
        }
        Some(out)
    }

    pub(super) fn show(&self, s: &State, pad: bool) {
        let mut card = overlay::SettingsCard {
            advanced: self.advanced,
            pad,
            ..Default::default()
        };
        if let Some((title, rows)) = self.pages.get(self.page) {
            let first = self.row.saturating_sub(7);
            card.title = title.to_uppercase();
            card.page = format!(
                "{} / {}",
                self.page + 1 - self.range().start,
                self.range().len()
            );
            if self.advanced {
                let row = &rows[self.row];
                card.details = wrap(&row.help, 62);
                if row.target != "!" {
                    let timing = if row.key == "frame_generator" && (row.value == "xess" || larp_gpu::dlssfg::xess_named()) {
                        "Next launch"
                    } else if row.key == "mvfg_target" {
                        if opti_runtime() { "Next launch" } else { "Live with MVFG, FSR or XeSS" }
                    } else if row.key == "mvfg_strength" {
                        "Live with MVFG"
                    } else if matches!(row.key.as_str(), "saturation" | "film_grain") {
                        "Live"
                    } else if row.target.contains('=') {
                        "Multiple settings"
                    } else if row.choices.len() == 1 {
                        "Fixed"
                    } else {
                        let k = match row.key.as_str() {
                            "fps" => "frame_rate",
                            "sharpening" => "upscaler_sharpening",
                            "upscaler_mode" | "frame_generation" | "frame_generator"
                            | "texture_detail" | "exposure" | "neural_rendering" => row.key.as_str(),
                            _ => row.target.as_str(),
                        };
                        match s
                            .opts
                            .iter()
                            .find(|o| o.def.key == k)
                            .map(|o| o.when(s.live))
                        {
                            _ if matches!(k, "frame_generator" | "frame_generation" | "upscaler_mode" | "upscaler_sharpening")
                                && opti_runtime() => "Next launch",
                            Some(When::Now) => "Live",
                            Some(When::Reset) => "Graphics reset",
                            _ => "Next launch",
                        }
                    };
                    card.details
                        .push(format!("Default · {}     /     {timing}", row.default));
                }
            }
            card.selected = self.row - first;
            card.editing = self.edit.is_some();
            for (i, row) in rows.iter().skip(first).take(8).enumerate() {
                let edit = self.edit.filter(|_| i == card.selected);
                let label = row
                    .choices
                    .get(edit.unwrap_or_else(|| row.index()))
                    .map_or("Open launcher", |c| c.1.as_str());
                card.rows.push((row.label.clone(), label.to_owned()));
            }
            let hint = if self.edit.is_some() {
                if pad {
                    "Press A to save this choice."
                } else {
                    "Press Enter to save this choice."
                }
            } else if rows[self.row].target == "!" {
                "Change the game folder in launcher setup."
            } else if rows[self.row].key == "frame_generator" {
                "Switching to or from XeSS FG requires a restart. XeSS uses 2x."
            } else if rows[self.row].key == "mvfg_target" {
                if opti_runtime() {
                    "OptiScaler uses FSR 2x. Target changes apply on restart."
                } else {
                    "MVFG, FSR or XeSS adds frames toward the target. Real FPS can exceed it."
                }
            } else if rows[self.row].key == "mvfg_strength" {
                "Requires Built-in MVFG, 2x and a target. Allows 3x during dips."
            } else if matches!(
                rows[self.row].key.as_str(),
                "frame_generator" | "frame_generation"
            ) {
                "The active generator may limit the multiplier. FSR supports 2x."
            } else if matches!(
                rows[self.row].key.as_str(),
                "hdr"
                    | "hdr_peak"
                    | "hdr_paper_white"
                    | "renodx"
                    | "display_mode"
                    | "resolution"
                    | "upscaler"
                    | "aniso_16"
                    | "reflection_opaque"
                    | "reflection_glass"
                    | "reflection_water"
            ) {
                "This setting takes effect on the next launch."
            } else {
                "Changes are saved when you confirm a choice."
            };
            let (msg, warning) = self.message.unwrap_or((hint, false));
            card.status = msg.to_owned();
            card.warning = warning;
        } else {
            card.title = "SETTINGS".into();
            card.status = "Open KXR through the updated launcher to load settings.".into();
            card.warning = true;
        }
        overlay::show_settings_card(card);
    }

    pub(super) fn act(&mut self, s: &mut State, act: u32) {
        if act & BACK != 0 && self.edit.is_none() {
            close(s);
            return;
        }
        if self.range().is_empty() {
            return;
        }
        self.message = None;
        let rows = &self.pages[self.page].1;
        let row = &rows[self.row];
        if let Some(i) = self.edit {
            if act & BACK != 0 {
                self.edit = None;
            } else if act & (LEFT | RIGHT) != 0 {
                self.edit = Some(cycle(i, row.choices.len(), act & LEFT != 0));
            } else if act & CONFIRM != 0 {
                let value = row.choices[i].0.clone();
                if row.value == value {
                    self.edit = None;
                    return;
                }
                match self.commit(s, value) {
                    Ok(note) => {
                        self.edit = None;
                        self.message = Some((note, false));
                    }
                    Err(msg) => self.message = Some((msg, true)),
                }
            }
        } else if act & (PREV_PAGE | NEXT_PAGE | LEFT | RIGHT) != 0 {
            let range = self.range();
            self.page = range.start
                + cycle(
                    self.page - range.start,
                    range.len(),
                    act & (PREV_PAGE | LEFT) != 0,
                );
            self.row = 0;
        } else if act & (UP | DOWN) != 0 {
            self.row = cycle(self.row, rows.len(), act & UP != 0);
        } else if act & CONFIRM != 0 && row.target != "!" && row.choices.len() > 1 {
            self.edit = Some(row.index());
        }
    }

    fn update(&mut self, key: &str, value: &str) {
        for row in self.pages.iter_mut().flat_map(|p| &mut p.1) {
            if row.key == key || row.target == key {
                row.value = value.to_owned();
            }
        }
    }

    fn resolve(&self, key: &str, changes: &mut BTreeMap<String, String>) -> bool {
        let matches = |list: &str, v: &str| list == "*" || list.split(',').any(|item| item == v);
        let mut adjusted = false;
        for [action, condition, values, field, conflicts, replacement] in &self.rules {
            if action != "*" && action != key {
                continue;
            }
            let get = |k: &str| {
                let row = self.pages.iter().flat_map(|p| &p.1).find(|r| r.key == k)?;
                let v = changes.get(k).unwrap_or(&row.value);
                Some(if v == "@default" {
                    self.inherited.get(k).unwrap_or(v)
                } else {
                    v
                })
            };
            if get(condition).is_some_and(|v| matches(values, v))
                && get(field).is_some_and(|v| v != replacement && matches(conflicts, v))
                && self.pages.iter().flat_map(|p| &p.1).any(|r| {
                    r.key == *field
                        && r.target != "!"
                        && r.choices.iter().any(|(v, _)| v == replacement)
                })
            {
                changes.insert(field.clone(), replacement.clone());
                adjusted = true;
            }
        }
        adjusted
    }

    fn commit(&mut self, s: &mut State, value: String) -> Result<&'static str, &'static str> {
        let row = &self.pages[self.page].1[self.row];
        let key = row.key.clone();
        let target = row.target.clone();
        let mut edits = Vec::new();
        let mut restart = false;
        let mut reset = false;
        let mut delta = BTreeMap::from([(key.clone(), value.clone())]);
        let adjusted = self.resolve(&key, &mut delta);
        let mut changes = self.changes.clone();
        let mut file = file::File::parse(&s.file.text());
        let switches = s.path.with_file_name("kxr-switches.tsv");
        let mut kept: Vec<[String; 3]> = std::fs::read_to_string(&switches)
            .unwrap_or_default()
            .lines()
            .filter_map(|l| l.split('\t').map(String::from).collect::<Vec<_>>().try_into().ok())
            .collect();
        let mut remembered = false;
        let mut restored = false;
        for (k, requested) in &delta {
            let row = self
                .pages
                .iter()
                .flat_map(|p| &p.1)
                .find(|r| r.key == *k)
                .ok_or("Unknown setting.")?;
            if row.target == "-" {
                changes.insert(k.clone(), requested.clone());
                continue;
            }
            // A grouped switch keeps the player's own values while it is on, and puts them
            // back when it goes off. The launcher uses the same file (Store.cs).
            let mut own: Vec<[String; 3]> = Vec::new();
            if row.target.contains('=') {
                let group: Vec<_> = row.target.split(',').filter_map(|p| p.split_once('=')).collect();
                let now = |field: &str| {
                    file.entries()
                        .filter(|e| e.key == field)
                        .last()
                        .map_or("default", |e| e.value)
                        .to_owned()
                };
                let on = group.iter().all(|(f, v)| now(f).eq_ignore_ascii_case(v));
                if on == (requested == "1") {
                    continue;
                }
                own = kept.iter().filter(|r| r[0] == *k).cloned().collect();
                kept.retain(|r| r[0] != *k);
                if on {
                    restored = true;
                } else {
                    kept.extend(group.iter().map(|(f, _)| [k.clone(), f.to_string(), now(f)]));
                    remembered = true;
                }
            }
            for item in row.target.split(',') {
                let (field, v) = match item.split_once('=') {
                    Some((k, on)) if requested == "1" => (k, on),
                    Some((k, _)) => (
                        k,
                        own.iter()
                            .rfind(|r| r[1] == k && pick(s, k, &r[2]).is_some())
                            .map_or("@default", |r| r[2].as_str()),
                    ),
                    None => (item, requested.as_str()),
                };
                let (index, to) = pick(s, field, v).ok_or("Unsupported value for this build.")?;
                let def = s.opts[index].def;
                file.set(
                    field,
                    to.map_or("default", |i| def.choices[i].text),
                    def.page,
                );
                edits.push((index, to));
            }
        }
        let ini_edits = edits.len();
        let kept: String = kept.iter().map(|r| r.join("\t") + "\n").collect();
        if remembered {
            save(&switches, &kept).map_err(|_| "Could not save. Check the data folder.")?;
        }
        if ini_edits > 0 {
            save(&s.path, &file.text())
                .map_err(|_| "Could not save settings.ini. Check the data folder.")?;
        }
        if restored && !remembered {
            let _ = save(&switches, &kept);
        }
        if changes != self.changes {
            let mut text = String::from("KXR-F10-1\n");
            for (k, v) in &changes {
                text.push_str(&format!("{k}\t{v}\n"));
            }
            if save(&s.path.with_file_name("kxr-f10.ini"), &text).is_err() {
                if ini_edits > 0 && save(&s.path, &s.file.text()).is_err() {
                    return Err("Partial save. Review settings before restarting.");
                }
                return Err("Could not save. Check the data folder.");
            }
            // Apply the generator before asking for a multiplier. Never try to
            // use a backend that will only be created on restart.
            // XeSS owns the swap chain for the entire session. Save a
            // backend switch without disabling the currently running one.
            let pending_xess = changes.get("frame_generator").is_some_and(|v|
                (v == "xess") != larp_gpu::dlssfg::xess_named());
            for k in [
                "frame_generator",
                "frame_generation",
                "sharpening",
                "upscaler_mode",
                "fps",
                "texture_detail",
                "exposure",
                "neural_rendering",
            ] {
                let Some(v) = changes.get(k) else { continue };
                if self.changes.get(k) == Some(v) {
                    continue;
                }
                if pending_xess && matches!(k, "frame_generator" | "frame_generation") {
                    restart = true;
                    continue;
                }
                if opti_runtime() && matches!(k, "upscaler_mode" | "frame_generation" | "frame_generator" | "sharpening") {
                    restart = true;
                    continue;
                }
                if changes.contains_key("upscaler")
                    && matches!(
                        k,
                        "upscaler_mode" | "frame_generation" | "frame_generator" | "sharpening"
                    )
                    && !(k == "frame_generation" && v == "off")
                {
                    restart = true;
                    continue;
                }
                let game = match k {
                    "fps" => "frame_rate",
                    "sharpening" => "upscaler_sharpening",
                    _ => k,
                };
                if let Some(edit) = pick(s, game, v) {
                    edits.push(edit);
                } else {
                    restart = true;
                }
            }
            // Apply dependent changes too, e.g. disabling the target also clears
            // automatic strength. Only publish settings after the save succeeds.
            let mut live = false;
            for (field, v) in &delta {
                let applied = match field.as_str() {
                    "mvfg_target" | "mvfg_strength" if pending_xess => {
                        restart = true;
                        false
                    }
                    "mvfg_target" if opti_runtime() => {
                        restart = true;
                        false
                    }
                    "mvfg_target" | "mvfg_strength" => larp_gpu::mvfg_target::edit(field, v),
                    "saturation" => larp_gpu::planes::set_saturation(v),
                    "film_grain" => larp_gpu::planes::set_grain(v),
                    _ => false,
                };
                live |= applied && field == &key;
            }
            restart |= (!live && edits.len() == ini_edits) || delta.contains_key("upscaler");
            for (k, v) in &changes {
                self.update(k, v);
            }
            self.changes = changes;
        }
        if ini_edits > 0 {
            s.file = file;
            for &(index, to) in &edits[..ini_edits] {
                let def = s.opts[index].def;
                self.update(def.key, to.map_or("@default", |i| def.choices[i].text));
            }
        }
        for (index, to) in edits {
            let opt = &mut s.opts[index];
            // Explicit F10 edits supersede the corresponding launch value.
            opt.env = None;
            opt.wanted = to;
            match opt.when(s.live) {
                When::Start(_) => restart = true,
                When::Reset => reset = true,
                When::Now => {}
            }
            apply_change(s, index, to);
        }
        if target != "-" {
            self.update(&key, &value);
        }
        for row in self
            .pages
            .iter_mut()
            .flat_map(|p| &mut p.1)
            .filter(|r| r.target.contains('='))
        {
            let on = row.target.split(',').all(|pair| {
                pair.split_once('=').is_some_and(|(k, v)| {
                    pick(s, k, v).is_some_and(|(i, to)| s.opts[i].wanted == to)
                })
            });
            row.value = if on { "1" } else { "0" }.to_owned();
        }
        Ok(if adjusted && restart {
            "Conflicting settings adjusted. Restart to apply all changes."
        } else if adjusted {
            "Saved. Conflicting settings adjusted automatically."
        } else if restart {
            "Saved. Restart the game to apply all changes."
        } else if reset {
            "Saved. Applied on the next graphics reset."
        } else {
            "Saved. Change requested for this session."
        })
    }
}

fn opti_runtime() -> bool {
    std::env::var("KESTREL_SR").as_deref() == Ok("optiscaler")
}

fn pick(s: &State, key: &str, value: &str) -> Option<(usize, Pick)> {
    let i = s.opts.iter().position(|o| o.def.key == key)?;
    let value = if value == "@default" {
        "default"
    } else {
        value
    };
    super::super::parse(s.opts[i].def, value).map(|p| (i, p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Opt;

    #[test]
    fn kxr_easy_confirm_cancel_and_persist() {
        let Some(dir) = std::env::var_os("KXR_EASY_TEST") else {
            return;
        };
        let root = std::path::PathBuf::from(dir);
        let path = root.join("settings.ini");
        let opts = larp_game::settings::SETTINGS
            .iter()
            .map(|def| Opt {
                def,
                wanted: None,
                running: None,
                title: None,
                queued: None,
                env: None,
            })
            .collect();
        let mut s = State {
            path,
            file: file::File::parse("; keep my comment\n"),
            opts,
            menu: Menu::default(),
            manager: None,
            live: false,
            applied: false,
        };
        let mut menu = Easy::load(&s);
        assert!(menu.pages.len() >= 5);
        for (_, rows) in &menu.pages {
            for row in rows {
                if row.target.contains('=') {
                    for pair in row.target.split(',') {
                        let (k, v) = pair.split_once('=').unwrap();
                        assert!(pick(&s, k, v).is_some(), "{pair}");
                    }
                } else if !matches!(row.target.as_str(), "-" | "!") {
                    for (v, _) in &row.choices {
                        assert!(pick(&s, &row.target, v).is_some(), "{} {v}", row.target);
                    }
                }
            }
        }
        let first = menu.pages[0].1[0].value.clone();
        for key in [CONFIRM, RIGHT, BACK] {
            menu.act(&mut s, key);
        }
        assert_eq!(menu.pages[0].1[0].value, first);
        assert!(menu.changes.is_empty());
        for key in [CONFIRM, RIGHT, CONFIRM] {
            menu.act(&mut s, key);
        }
        assert_ne!(menu.pages[0].1[0].value, first);
        assert!(
            std::fs::read_to_string(root.join("kxr-f10.ini"))
                .unwrap()
                .contains(&format!("resolution\t{}", menu.pages[0].1[0].value))
        );
        menu.act(&mut s, NEXT_PAGE);
        assert_eq!(menu.page, 1);
        for (key, value) in [
            ("frame_generator", "mvfg"), ("frame_generation", "2x"),
            ("mvfg_target", "75"), ("mvfg_strength", "1"), ("saturation", "1.20"),
        ] {
            menu.row = menu.pages[menu.page].1.iter().position(|r| r.key == key).unwrap();
            let msg = menu.commit(&mut s, value.into()).unwrap();
            if key.starts_with("mvfg_") || key == "saturation" {
                assert!(!msg.contains("Restart"), "{key}: {msg}");
                assert_eq!(menu.changes[key], value);
            }
        }
        let page = menu.page;
        menu.page = menu.pages.iter().position(|p| p.1.iter().any(|r| r.key == "film_grain")).unwrap();
        menu.row = menu.pages[menu.page].1.iter().position(|r| r.key == "film_grain").unwrap();
        for value in ["medium", "off", "strong"] {
            let msg = menu.commit(&mut s, value.into()).unwrap();
            assert!(!msg.contains("Restart"), "film_grain: {msg}");
        }
        assert!(std::fs::read_to_string(root.join("kxr-f10.ini")).unwrap().contains("film_grain\tstrong"));
        menu.commit(&mut s, "off".into()).unwrap();
        menu.page = page;
        let saved = std::fs::read_to_string(root.join("kxr-f10.ini")).unwrap();
        assert!(saved.contains("mvfg_target\t75") && saved.contains("mvfg_strength\t1")
            && saved.contains("saturation\t1.20"));
        menu.row = menu.pages[menu.page].1.iter().position(|r| r.key == "mvfg_target").unwrap();
        menu.commit(&mut s, "off".into()).unwrap();
        assert_eq!(menu.changes["mvfg_strength"], "0");
        for (key, value) in [
            ("frame_generator", "fsr"),
            ("frame_generation", "2x"),
            ("mvfg_target", "72"),
            ("sharpening", "0.7"),
        ] {
            menu.row = menu.pages[menu.page]
                .1
                .iter()
                .position(|r| r.key == key)
                .unwrap();
            menu.commit(&mut s, value.into()).unwrap();
        }
        let output = std::fs::read_to_string(root.join("kxr-f10.ini")).unwrap();
        assert!(output.contains("mvfg_target\t72") && output.contains("mvfg_strength\t0"));
        menu.row = menu.pages[menu.page].1.iter().position(|r| r.key == "frame_generator").unwrap();
        let note = menu.commit(&mut s, "xess".into()).unwrap();
        assert!(note.contains("Restart"));
        assert_eq!(menu.changes["frame_generator"], "xess");
        assert_eq!(menu.changes["mvfg_target"], "72");
        assert_eq!(menu.changes["frame_generation"], "2x");
        assert!(!larp_gpu::dlssfg::xess_named());
        menu.commit(&mut s, "fsr".into()).unwrap();
        assert!(output.contains("frame_generation\t2x") && output.contains("sharpening\t0.7"));
        let mut requested = BTreeMap::from([("frame_generation".to_string(), "4x".to_string())]);
        assert!(menu.resolve("frame_generation", &mut requested));
        assert_eq!(requested["frame_generator"], "mvfg");
        requested.insert("frame_generator".into(), "fsr".into());
        assert!(menu.resolve("frame_generator", &mut requested));
        assert_eq!(requested["frame_generation"], "2x");
        requested.insert("upscaler".into(), "off".into());
        assert!(menu.resolve("upscaler", &mut requested));
        assert_eq!(requested["frame_generation"], "off");
        assert_eq!(requested["sharpening"], "off");
        requested.insert("frame_generation".into(), "2x".into());
        assert!(menu.resolve("frame_generation", &mut requested));
        assert_eq!(requested["upscaler"], "fsr");
        menu.row = 0;
        menu.page = menu
            .pages
            .iter()
            .position(|p| p.1.iter().any(|r| r.key == "reflection_quality"))
            .unwrap();
        menu.row = menu.pages[menu.page].1.iter().position(|r| r.key == "reflection_quality").unwrap();
        menu.commit(&mut s, "low".into()).unwrap();
        let text = std::fs::read_to_string(&s.path).unwrap();
        assert!(text.contains("reflection_quality = low") && text.contains("keep my comment"));
        menu.page = menu
            .pages
            .iter()
            .position(|p| p.1.iter().any(|r| r.key == "light_rt"))
            .unwrap();
        menu.row = menu.pages[menu.page]
            .1
            .iter()
            .position(|r| r.key == "light_rt")
            .unwrap();
        // Lighter ray tracing on and off again leaves the player's own values.
        let lights = |s: &State| {
            ["reflection_quality", "rt_local_shadows", "rt_lod_light_shadows", "rt_dynamic_shadows", "volumetrics_quality"]
                .map(|k| s.file.entries().filter(|e| e.key == k).last().map_or("default", |e| e.value).to_owned())
        };
        let own = lights(&s);
        assert_eq!(own[0], "low");
        for _ in 0..2 {
            menu.commit(&mut s, "1".into()).unwrap();
            assert_eq!(lights(&s), ["low", "low", "off", "off", "low"]);
            assert!(std::fs::read_to_string(root.join("kxr-switches.tsv")).unwrap()
                .contains("light_rt\treflection_quality\tlow"));
            menu.commit(&mut s, "0".into()).unwrap();
            assert_eq!(lights(&s), own);
        }
        menu.commit(&mut s, "1".into()).unwrap();
        assert!(
            std::fs::read_to_string(&s.path)
                .unwrap()
                .contains("rt_local_shadows = low")
        );
        menu.select(true);
        assert!(menu.advanced && menu.range().len() >= 12);
        menu.act(&mut s, PREV_PAGE);
        assert_eq!(menu.page, menu.pages.len() - 1);
        menu.act(&mut s, NEXT_PAGE);
        assert_eq!(menu.page, menu.split);
        let select = |menu: &mut Easy, key: &str| {
            menu.page = menu
                .range()
                .find(|&p| menu.pages[p].1.iter().any(|r| r.key == key))
                .unwrap();
            menu.row = menu.pages[menu.page]
                .1
                .iter()
                .position(|r| r.key == key)
                .unwrap();
        };
        assert!(menu.pages.iter().flat_map(|p| &p.1).all(|r| !matches!(
            r.key.as_str(), "preload_threads" | "pipeline_mode" | "game_dir" | "mods_enabled"
                | "console" | "after_launch" | "check_updates"
        )));
        select(&mut menu, "texture_bias");
        for a in [CONFIRM, RIGHT, CONFIRM] {
            menu.act(&mut s, a);
        }
        assert_eq!(menu.changes["texture_bias"], "raw");
        select(&mut menu, "vehicle_hd");
        for a in [CONFIRM, RIGHT, CONFIRM] {
            menu.act(&mut s, a);
        }
        assert!(
            std::fs::read_to_string(&s.path)
                .unwrap()
                .contains("vehicle_hd_count = 0")
        );
        select(&mut menu, "antilag2");
        menu.commit(&mut s, "on".into()).unwrap();
        assert_eq!(menu.changes["frame_generation"], "off");
        menu.select(false);
        select(&mut menu, "frame_generation");
        assert_eq!(menu.pages[menu.page].1[menu.row].value, "off");
        menu.commit(&mut s, "2x".into()).unwrap();
        assert!(
            std::fs::read_to_string(&s.path)
                .unwrap()
                .contains("antilag2 = off")
        );
        select(&mut menu, "motion_blur_scale");
        for a in [CONFIRM, RIGHT, CONFIRM] {
            menu.act(&mut s, a);
        }
        select(&mut menu, "aniso_16");
        for a in [CONFIRM, RIGHT, CONFIRM] {
            menu.act(&mut s, a);
        }
        assert_eq!(menu.changes["aniso_16"], "2");
        menu.select(true);
        select(&mut menu, "motion_blur_scale");
        assert_eq!(menu.pages[menu.page].1[menu.row].value, "0.25");
        menu.act(&mut s, CONFIRM);
        menu.act(&mut s, RIGHT);
        menu.select(false);
        assert!(menu.edit.is_none());
        s.menu.easy = Some(menu);
        for k in [ADVANCED, TOGGLE, ADVANCED, ADVANCED] {
            handle_input(&mut s, 0, false, &[]);
            assert!(handle_input(&mut s, k, true, &[]));
            assert_eq!(s.menu.easy.as_ref().unwrap().advanced, k == ADVANCED);
        }
        assert!(!s.menu.open);
    }
}
