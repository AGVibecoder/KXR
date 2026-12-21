// Offline vector export of the original KXR skyline. Only skyline.xaml ships.
// Run with node from the launcher directory to regenerate.
const innerWidth=1240,innerHeight=760,devicePixelRatio=1,fs=require("fs");
let paths="",shape="",cloud=false,skyStart="",saved={},series=0;
const f=x=>+x.toFixed(2);
const color=s=>s[0]=="#"?s:("#"+s.match(/[\d.]+/g).map(Number).map((v,i)=>Math.round(i==3?v*255:v).toString(16).padStart(2,"0")).reverse().map((_,i,a)=>a[[0,3,2,1][i]]).join(""));
const grad=(type,props)=>({stops:"",addColorStop(o,c){this.stops+='<GradientStop Offset="'+o+'" Color="'+color(c)+'"/>'},output(){return '<'+type+'GradientBrush MappingMode="Absolute" '+props+'>'+this.stops+'</'+type+'GradientBrush>'}});
function draw(data,stroke=false){
 const brush=stroke?pen.strokeStyle:pen.fillStyle;
 const extra=stroke?' StrokeThickness="'+f(pen.lineWidth)+'" StrokeStartLineCap="Round" StrokeEndLineCap="Round"':'';
 const d='<Path Data="'+data+'"'+extra;
 paths+=typeof brush==='string'?d+(stroke?' Stroke':' Fill')+'="'+color(brush)+'"/>\n':d+'><Path.Fill>'+brush.output()+'</Path.Fill></Path>\n';
}
const pen={
 setTransform(){},save(){saved={fill:this.fillStyle};paths+='<Canvas>'},restore(){paths+='</Canvas>';this.fillStyle=saved.fill;},
 set filter(s){paths+='<Canvas.Effect><BlurEffect Radius="10"/></Canvas.Effect>'},
 createLinearGradient(x,y,x1,y1){return grad('Linear','StartPoint="'+x+','+y+'" EndPoint="'+x1+','+y1+'"')},
 createRadialGradient(x,y,_,a,b,r){return grad('Radial','Center="'+x+','+y+'" GradientOrigin="'+x+','+y+'" RadiusX="'+r+'" RadiusY="'+r+'"')},
 fillRect(x,y,w,h){draw('M'+f(x)+','+f(y)+'h'+f(w)+'v'+f(h)+'h'+f(-w)+'Z')},
 beginPath(){shape=''},moveTo(x,y){shape+='M'+f(x)+','+f(y)},lineTo(x,y){shape+='L'+f(x)+','+f(y)},
 quadraticCurveTo(a,b,x,y){shape+='Q'+f(a)+','+f(b)+' '+f(x)+','+f(y)},closePath(){shape+='Z'},
 arc(x,y,r){this.ellipse(x,y,r,r)},ellipse(x,y,w,h){let a='A'+f(w)+','+f(h)+' 0 1 0 ';shape='M'+f(x-w)+','+f(y)+a+f(x+w)+','+f(y)+a+f(x-w)+','+f(y)+'Z'},
 fill(){draw(shape)},stroke(){draw(shape,true)},rect(){},clip(){},translate(){},scale(){},
 drawImage(){paths+='<Rectangle Width="1240" Height="167" Canvas.Top="502" Opacity=".18"><Rectangle.Fill><VisualBrush Visual="{Binding ElementName=City}" ViewboxUnits="Absolute" Viewbox="0,335,1240,167"><VisualBrush.RelativeTransform><ScaleTransform ScaleY="-1" CenterY=".5"/></VisualBrush.RelativeTransform></VisualBrush></Rectangle.Fill></Rectangle>'}
};
function rng(seed) { return () => { seed |= 0; seed = seed + 0x6D2B79F5 | 0; let t = Math.imul(seed ^ seed >>> 15, 1 | seed); t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t; return ((t ^ t >>> 14) >>> 0) / 4294967296; }; }

function drawSky() {
  const c = {getContext:()=>pen};
  const W = innerWidth, H = innerHeight, dpr = Math.min(devicePixelRatio || 1, 2);
  c.width = Math.round(W * dpr); c.height = Math.round(H * dpr);
  const g = c.getContext('2d');
  g.setTransform(dpr, 0, 0, dpr, 0, 0);
  const hz = Math.round(H * 0.66);
  const sx = W * 0.71, sr = Math.max(46, H * 0.085), sy = hz + sr * 0.35;

  // Sky
  let gr = g.createLinearGradient(0, 0, 0, hz);
  gr.addColorStop(0, '#07060c'); gr.addColorStop(.32, '#120c21'); gr.addColorStop(.58, '#2f1233');
  gr.addColorStop(.78, '#7a2645'); gr.addColorStop(.91, '#d24c3f'); gr.addColorStop(1, '#ff9a48');
  g.fillStyle = gr; g.fillRect(0, 0, W, hz + 1);

  // Glow of the setting sun
  g.globalCompositeOperation = 'screen';
  gr = g.createRadialGradient(sx, sy, 0, sx, sy, W * 0.6);
  gr.addColorStop(0, 'rgba(255,190,120,.75)'); gr.addColorStop(.12, 'rgba(255,120,90,.35)'); gr.addColorStop(.4, 'rgba(160,40,90,.12)'); gr.addColorStop(1, 'rgba(0,0,0,0)');
  g.fillStyle = gr; g.fillRect(0, 0, W, hz);
  g.globalCompositeOperation = 'source-over';

  // Long, low clouds lit from below
  const r = rng(7);
  g.save();
  g.filter = 'blur(' + Math.max(3, H * 0.006) + 'px)';
  for (let i = 0; i < 22; i++) {
    const y = hz - Math.pow(r(), 1.6) * hz * 0.62 - 6;
    const w = W * (0.12 + r() * 0.42), x = r() * W * 1.2 - W * 0.1, h = 1.5 + r() * 6 * (1 - y / hz) + 1;
    const near = 1 - (hz - y) / (hz * 0.62);
    const warm = near * 0.9;
    g.fillStyle = 'rgba(' + Math.round(140 + 115 * warm) + ',' + Math.round(60 + 70 * warm) + ',' + Math.round(110 - 30 * warm) + ',' + (0.12 + r() * 0.3).toFixed(2) + ')';
    g.beginPath(); g.ellipse(x, y, w / 2, h, 0, 0, Math.PI * 2); g.fill();
  }
  g.restore();

  // Sun disk, cut by the horizon
  g.save();
  g.beginPath(); g.rect(0, 0, W, hz); g.clip();
  gr = g.createRadialGradient(sx, sy, 0, sx, sy, sr);
  gr.addColorStop(0, '#fff4dc'); gr.addColorStop(.55, '#ffd08a'); gr.addColorStop(.85, '#ff8f4f'); gr.addColorStop(1, 'rgba(255,110,70,0)');
  g.fillStyle = gr; g.beginPath(); g.arc(sx, sy, sr, 0, Math.PI * 2); g.fill();
  g.restore();

  // Skyline: a far, hazy layer and a near, dark one with lit windows
  const beacons = [];
  const lights = [];
  const city = (seed, color, scale, minH, maxH, windows) => {
    const q = rng(seed);
    let x = -10;
    g.fillStyle = color;
    while (x < W + 10) {
      const w = (8 + q() * 26) * scale;
      const center = Math.exp(-Math.pow((x / W - 0.33) / 0.15, 2)) + 0.55 * Math.exp(-Math.pow((x / W - 0.9) / 0.08, 2));
      const h = (minH + q() * 10 + center * q() * maxH * (0.45 + q() * 0.75)) * scale;
      g.fillRect(x, hz - h, w + 0.6, h + 1);
      if (h > maxH * 0.5 * scale && q() < 0.5) { const inset = w * (0.18 + q() * 0.2); g.fillRect(x + inset, hz - h - h * 0.08, w - inset * 2, h * 0.08 + 1); }
      if (h > maxH * 0.62 * scale && q() < 0.45) {
        g.fillRect(x + w / 2 - 0.6, hz - h - h * 0.22, 1.2, h * 0.22);
        beacons.push([x + w / 2, hz - h - h * 0.22]);
      }
      if (windows) for (let i = 0, n = Math.floor(h * w / 140); i < n; i++) {
        if (q() < 0.72) continue;
        lights.push([x + 2 + q() * (w - 4), hz - 3 - q() * (h - 6), q()]);
      }
      x += w + (q() < 0.2 ? q() * 14 * scale : 0);
    }
  };
  city(11, 'rgba(70,30,72,.75)', 0.8, 8, H * 0.2, false);
  g.fillStyle = 'rgba(255,140,90,.22)'; g.fillRect(0, hz - 2, W, 2);
  city(29, '#0d0a12', 1, 4, H * 0.17, true);
  for (const [x, y, t] of lights) {
    g.fillStyle = t < 0.82 ? 'rgba(255,196,130,' + (0.35 + t * 0.5).toFixed(2) + ')' : 'rgba(150,200,255,.6)';
    g.fillRect(x, y, 1.6, 1.6);
  }

  paths='<Canvas Name="City" Width="1240" Height="502" ClipToBounds="True">'+paths+'</Canvas>';
  // Water
  gr = g.createLinearGradient(0, hz, 0, H);
  gr.addColorStop(0, '#2a1226'); gr.addColorStop(.25, '#140b18'); gr.addColorStop(1, '#060509');
  g.fillStyle = gr; g.fillRect(0, hz, W, H - hz);
  // Sky reflected, faint
  g.save(); g.globalAlpha = 0.18; g.translate(0, hz * 2); g.scale(1, -1);
  g.drawImage(c, 0, (hz - H * 0.22) * dpr, W * dpr, H * 0.22 * dpr, 0, hz - H * 0.22, W, H * 0.22);
  g.restore();
  // The sun's path on the water
  const w2 = rng(3);
  g.globalCompositeOperation = 'screen';
  for (let y = hz + 2; y < H; y += 2 + (y - hz) / 60) {
    const k = (y - hz) / (H - hz);
    const spread = sr * (0.9 + k * 3.2);
    for (let n = 0; n < 3 + k * 6; n++) {
      const len = (6 + w2() * 40) * (1 + k * 1.5), x = sx + (w2() - 0.5) * 2 * spread * Math.pow(w2(), 0.7);
      const a = (1 - k) * (0.25 + w2() * 0.55) * (1 - Math.abs(x - sx) / (spread * 1.2));
      if (a <= 0.02) continue;
      g.fillStyle = 'rgba(255,' + Math.round(150 + 70 * (1 - k)) + ',' + Math.round(90 + 50 * (1 - k)) + ',' + a.toFixed(2) + ')';
      g.fillRect(x - len / 2, y, len, 1 + k * 1.4);
    }
  }
  // Window lights reflected as broken vertical streaks
  for (const [x, , t] of lights) {
    if (t > 0.35) continue;
    for (let y = hz + 2; y < hz + (H - hz) * 0.35; y += 3) if (w2() < 0.55) {
      g.fillStyle = 'rgba(255,190,130,' + (0.12 * (1 - (y - hz) / ((H - hz) * 0.35))).toFixed(3) + ')';
      g.fillRect(x - 1, y, 3, 1);
    }
  }
  g.globalCompositeOperation = 'source-over';

  // Palms, close by on the left
  palm(g, W * 0.035, H + 20, H * 0.74, W * 0.07, 5);
  palm(g, W * 0.16, H + 30, H * 0.5, W * 0.045, 9);
  palm(g, W * -0.03, H + 10, H * 0.58, -W * 0.01, 13);


  for (const [x,y] of beacons.sort((a,b)=>a[1]-b[1]).slice(0,3)) {
    paths+='<Ellipse Name="Beacon'+(series++)+'" Fill="#FF524C" Canvas.Left="'+f(x-2)+'" Canvas.Top="'+f(y-2)+'" Width="4" Height="4"><Ellipse.Effect><DropShadowEffect BlurRadius="8" ShadowDepth="0" Color="#ff5442"/></Ellipse.Effect></Ellipse>';
  }
  fs.writeFileSync(__dirname+'/ui/skyline.xaml','<Viewbox xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" Stretch="Fill"><Canvas Width="1240" Height="760" ClipToBounds="True">'+paths+'</Canvas></Viewbox>');
}
drawSky();
function palm(g, x0, y0, h, lean, seed) {
  const q = rng(seed);
  const tx = x0 + lean, ty = y0 - h;
  const cx = x0 + lean * 0.15, cy = y0 - h * 0.55;
  g.fillStyle = '#050407';
  g.strokeStyle = '#050407';
  // Trunk: a tapered curve with ring marks
  const seg = 40, base = Math.max(9, h * 0.028), top = base * 0.45;
  const pt = t => [(1 - t) * (1 - t) * x0 + 2 * (1 - t) * t * cx + t * t * tx, (1 - t) * (1 - t) * y0 + 2 * (1 - t) * t * cy + t * t * ty];
  const left = [], right = [];
  for (let i = 0; i <= seg; i++) {
    const t = i / seg, [x, y] = pt(t), [x2, y2] = pt(Math.min(1, t + 0.01));
    const ang = Math.atan2(y2 - y, x2 - x) + Math.PI / 2, w = base + (top - base) * t;
    left.push([x + Math.cos(ang) * w / 2, y + Math.sin(ang) * w / 2]);
    right.push([x - Math.cos(ang) * w / 2, y - Math.sin(ang) * w / 2]);
  }
  g.beginPath();
  left.forEach(([x, y], i) => i ? g.lineTo(x, y) : g.moveTo(x, y));
  right.reverse().forEach(([x, y]) => g.lineTo(x, y));
  g.closePath(); g.fill();
  // Fronds
  const fronds = 11;
  for (let i = 0; i < fronds; i++) {
    const a = -Math.PI / 2 + (i / (fronds - 1) - 0.5) * Math.PI * 1.55 + (q() - 0.5) * 0.25;
    const len = h * (0.2 + q() * 0.1);
    const ex = tx + Math.cos(a) * len, droop = len * (0.35 + 0.45 * Math.abs(Math.cos(a)));
    const ey = ty + Math.sin(a) * len * 0.55 + droop;
    const mx = tx + Math.cos(a) * len * 0.55, my = ty + Math.sin(a) * len * 0.6 - len * 0.12;
    const at = t => [(1 - t) * (1 - t) * tx + 2 * (1 - t) * t * mx + t * t * ex, (1 - t) * (1 - t) * ty + 2 * (1 - t) * t * my + t * t * ey];
    g.lineWidth = Math.max(1.5, h * 0.006); g.lineCap = 'round';
    g.beginPath(); g.moveTo(tx, ty); g.quadraticCurveTo(mx, my, ex, ey); g.stroke();
    // Leaflets hang from the rib
    g.lineWidth = Math.max(1, h * 0.0032);
    for (let s = 0.12; s < 0.98; s += 0.045) {
      const [px, py] = at(s), [nx, ny] = at(s + 0.02);
      const dir = Math.atan2(ny - py, nx - px);
      const l = len * 0.2 * Math.sin(Math.PI * Math.min(1, s * 1.1)) + 2;
      for (const side of [-1, 1]) {
        const la = dir + side * 0.9 + 0.55;
        g.beginPath(); g.moveTo(px, py);
        g.quadraticCurveTo(px + Math.cos(dir + side * 0.6) * l * 0.5, py + Math.sin(dir + side * 0.6) * l * 0.5, px + Math.cos(la) * l, py + Math.sin(la) * l + l * 0.35);
        g.stroke();
      }
    }
  }
  // A few coconuts at the crown
  for (let i = 0; i < 3; i++) { g.beginPath(); g.arc(tx + (i - 1) * top * 0.9, ty + top * 0.9, top * 0.55, 0, Math.PI * 2); g.fill(); }
}

