// One thread per BC block. Match larp-formats' thin GFX10 S/D patterns.
cbuffer Params : register(b0) {
    uint width, height, pitch, bytes;
    uint src, dst, rowPitch, display;
    uint logX, logY, logTile, tailX;
    uint tailY;
};
ByteAddressBuffer tiled : register(t0);
RWByteAddressBuffer linearOut : register(u0);

uint spread4(uint v) {
    v = (v | (v << 2)) & 0x33;
    return (v | (v << 1)) & 0x55;
}

[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (id.x >= width || id.y >= height) return;
    uint x = id.x + tailX, y = id.y + tailY;
    uint tile = (y >> logY) * (pitch >> logX) + (x >> logX);
    x &= (1u << logX) - 1;
    y &= (1u << logY) - 1;
    uint micro;
    if (bytes == 16) {
        micro = display != 0 ? ((x & 1) << 4) | ((y & 1) << 5) | ((x & 2) << 5) | ((y & 2) << 6)
                             : ((y & 3) << 4) | ((x & 3) << 6);
    } else {
        micro = ((x & 1) << 3) | ((y & 1) << 4);
        micro |= display != 0 ? ((x & 6) << 4) | ((y & 2) << 6)
                              : ((x & 6) << 5) | ((y & 2) << 4);
    }
    uint inner = micro | (spread4(y >> 2) << 8) | (spread4(x >> (bytes == 16 ? 2 : 3)) << 9);
    uint from = src + (tile << logTile) + inner;
    uint to = dst + id.y * rowPitch + id.x * bytes;
    if (bytes == 16) linearOut.Store4(to, tiled.Load4(from));
    else linearOut.Store2(to, tiled.Load2(from));
}
