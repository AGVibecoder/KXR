// The last blur of the title's reflection denoiser (sr_denoising:CS_BilateralBlur and
// CS_BilateralBlurAndUpdateHistory), written anew: LARP_REFLECTION_DENOISER=1 only.
//
// What the title does, per pixel of a tile: 2 up to `max` samples (more where its history says the pixel is
// noisy) on a disk that grows with the roughness, each placed by a white-noise hash of pixel and frame, and
// weighted by the angle between the normals and by distance. Bindings, constants, early outs, tone curve
// and outputs here are the title's. What differs:
//  - The samples lie on a golden-angle spiral, turned per pixel by interleaved gradient noise that moves
//    with the frame. They cover the disk evenly, and what noise is left is fine-grained, which the
//    upscaler's history removes; a hash clumps, which shows as crawling grain.
//  - At least MIN_SAMPLES where the title blurs at all: its 2 leave a rough surface as noisy as it was.
//  - A sample of another roughness counts for less: polished and rough parts of one flat surface (wet and
//    dry road, chrome beside paint) do not run into each other.
//  - A pixel brighter than every neighbour that counts is brought down to the brightest of them: single
//    bright rays ("fireflies") do not survive the blur.
//
// REQUIRE_TILE_FLAG: the second program blurs only tiles whose word has a bit above the 24th, and copies
// the others.

#include "../replace/view_heap_layout.hlsli"

static const uint MIN_SAMPLES = 6u;
static const float PI = 3.14159265f;
static const float3 LUMA = float3(0.2126f, 0.7152f, 0.0722f);

cbuffer UserData : register(b0, space0) { uint4 ud[3]; };   // ud[1].x table 0, .y table 1; ud[2].z Other(260)
ByteAddressBuffer table_lists : register(t252, space1);

// A table's list entry; its bits 28 and 29 are flags of a raw view's shift, not part of the slot.
uint table_entry(uint table, uint b) { return table_lists.Load(((table + b) >> 5u) << 2u); }
uint table_slot(uint table, uint b) { return min(table_entry(table, b) & 0xCFFFFFFFu, NULL_SLOT); }

// Row `row` of a table's constant view (README "Descriptors").
float4 table_cbv(uint e, uint row)
{
    bool placed = (e >> 31u) != 0u;
    ByteAddressBuffer b = ResourceDescriptorHeap[min(placed ? HEAP_VIEW_SLOT : (e & 0x0FFFFFFFu), NULL_SLOT)];
    return asfloat(b.Load4((placed ? (e << 4u) : ((e >> 26u) & 12u)) + (row << 4u)));
}

// Two 12-bit octahedral coordinates in three 8-bit channels.
float3 unpack_normal(float3 packed)
{
    uint3 b = uint3(255.0f * packed);
    uint bits = b.x | (b.y << 8u) | (b.z << 16u);
    float2 o = float2(bits & 4095u, (bits >> 12u) & 4095u) * (2.0f / 4095.0f) - 1.0f;
    float z = 1.0f - abs(o.x) - abs(o.y);
    float t = saturate(-z);
    o += select(o >= 0.0f, -t, t);
    return normalize(float3(o, z));
}

[numthreads(8, 8, 1)]
void main(uint3 group : SV_GroupID, uint3 local : SV_GroupThreadID)
{
    uint t0 = ud[1].x, t1 = ud[1].y;
    Buffer<float4> tiles = ResourceDescriptorHeap[table_slot(t1, 0u)];
    uint tile = asuint(tiles[group.x + ud[2].z].x);

    uint constants = table_entry(t0, 4128u);
    float2 size = table_cbv(constants, 3u).xy;
    uint row = max(uint(size.x * 0.125f), 1u);
    uint number = tile & 0xFFFFFu;
    int2 p = int2(uint2(number % row, number / row) * 8u + local.xy);

    Texture2D<uint4> marks = ResourceDescriptorHeap[table_slot(t1, 96u)];
    uint mark = marks[p].y;
    if (mark == 0u) return;

    Texture2D<float4> colors = ResourceDescriptorHeap[table_slot(t1, 64u)];
    float3 color = colors[p].rgb;
    float4 k40 = table_cbv(constants, 40u), k41 = table_cbv(constants, 41u);

    bool blur = (mark & 4u) == 0u;
#ifdef REQUIRE_TILE_FLAG
    blur = blur && tile > 0xFFFFFFu;
#endif
    if (blur)
    {
        Texture2D<uint4> noise = ResourceDescriptorHeap[table_slot(t1, 32u)];
        Texture2D<float4> surfaces = ResourceDescriptorHeap[table_slot(t1, 128u)];
        float noisy = float(noise[p].x & 127u) / 127.0f;
        float4 surface = surfaces[p];
        float alpha = max(0.001f, surface.w * surface.w);
        if (k40.y < noisy && alpha > 0.001f)
        {
            float2 exposure = table_cbv(table_entry(t0, 704u), 0u).xy;   // and its inverse
            Texture2D<float4> adapted = ResourceDescriptorHeap[table_slot(t0, 2752u)];
            float curve = k41.x * adapted[int2(0, 0)].x;
            uint frame = asuint(table_cbv(table_entry(t0, 896u), 95u).x);

            int most = asint(k41.z);
            int count = min(max(int(lerp(2.0f, float(most), saturate(2.0f * noisy))), int(MIN_SAMPLES)), max(most, 2));
            float radius = 0.5f * size.y * lerp(0.001f, k41.y, saturate(8.0f * surface.w));
            float falloff = lerp(k41.w, 0.01f, saturate(surface.w));
            float sharpness = 1.0f / (k40.w * PI * alpha);
            float same = 1.0f / (0.05f + 0.35f * surface.w);
            float3 normal = unpack_normal(surface.xyz);

            color *= exposure.x;
            float3 center = color / (1.0f + dot(color, LUMA) * curve);
            float center_luma = dot(center, LUMA);

            float2 at = float2(p) + 0.5f;
            float2 moved = at + 5.588238f * float(frame & 63u);
            float turn = 2.0f * PI * frac(52.9829189f * frac(dot(moved, float2(0.06711056f, 0.00583715f))));

            float3 sum = 0.0f;
            float weights = 0.0f, brightest = 0.0f;
            for (int i = 0; i < count; i++)
            {
                float angle = turn + 2.39996323f * float(i);
                float2 off = radius * sqrt((float(i) + 0.5f) / float(count)) * float2(cos(angle), sin(angle));
                int2 q = int2(floor(at + off));
                if (any(q < 0) || any(q >= int2(size)) || all(q == p)) continue;
                if (marks[q].y == 0u) continue;
                float3 c = colors[q].rgb * exposure.x;
                if (!any(c != 0.0f)) continue;
                float4 other = surfaces[q];
                float facing = saturate(dot(normal, unpack_normal(other.xyz)));
                float w = saturate(1.0f - acos(facing) * sharpness) / (1.0f + dot(off, off) * falloff);
                w *= saturate(1.0f - abs(other.w - surface.w) * same);
                c /= 1.0f + dot(c, LUMA) * curve;
                sum += c * w;
                weights += w;
                if (w > 0.05f) brightest = max(brightest, dot(c, LUMA));
            }
            // Only with enough neighbours to judge by.
            if (weights > 1.0f && center_luma > brightest && center_luma > 0.0f) center *= brightest / center_luma;
            float3 result = (center + sum) / (1.0f + weights);
            // The curve's end is 1 / `curve`: rounding must not reach it.
            color = exposure.y * result / max(1.0f - dot(result, LUMA) * curve, 1e-4f);
        }
    }

    if (asuint(table_cbv(constants, 42u).x) != 0u && asuint(k40.z) != 0u)
    {
        // Shared-exponent 9:9:9:5, as the title packs it: a view of the target as one float.
        float3 c = clamp(color, 0.0f, 65408.0f);
        float top = max(max(max(c.r, 1.52587890625e-05f), c.g), c.b);
        uint step = (asuint(top) + 0x07804000u) & 0x7F800000u;
        uint3 m = asuint(c + asfloat(step));
        uint packed = ((step << 4u) + 0x10000000u) | (m.b << 18u) | (m.g << 9u) | (m.r & 511u);
        RWTexture2D<float4> target = ResourceDescriptorHeap[table_slot(t1, 192u)];
        target[p] = asfloat(packed).xxxx;
    }
    else
    {
        RWTexture2D<float4> target = ResourceDescriptorHeap[table_slot(t1, 160u)];
        target[p] = float4(color, 0.0f);
    }
}
