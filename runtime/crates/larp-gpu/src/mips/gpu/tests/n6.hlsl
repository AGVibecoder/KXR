// Offline throughput probe only. CPU verifies headers and Adler-32 first.
// One lane owns one stream and one column of the shared Huffman tables.
ByteAddressBuffer src : register(t0);
RWByteAddressBuffer dst : register(u0);
groupshared uint table[736][8];
static uint lane, ip, op, bits, endBit, written, capacity, pending;
#define T(i) table[(i)][lane]
static const uint order[19] = {16,17,18,0,8,7,9,6,10,5,11,4,12,3,13,2,14,1,15};
static const uint lengths[29] = {3,4,5,6,7,8,9,10,11,13,15,17,19,23,27,31,35,43,51,59,67,83,99,115,131,163,195,227,258};

uint peek() {
    uint2 pair = src.Load2(ip + (min(bits,endBit) >> 5) * 4);
    uint shift = bits & 31;
    return (pair.x >> shift) | (shift ? pair.y << (32-shift) : 0);
}
uint take(uint n) {
    uint v = peek() & ((1u << n)-1);
    bits += n;
    return v;
}
// Scratch 0..319 lengths, 320..639 sorted symbols, 640..703 counts
// and canonical codes, 704..719 insertion cursors.
void build(uint start, uint size, uint base) {
    uint i;
    [loop] for (i=0;i<16;i++) T(base+i)=0;
    [loop] for (i=0;i<size;i++) {
        uint n=T(start+i);
        if(n) T(base+n)++;
    }
    uint code=0, cursor=320+start;
    [loop] for (i=1;i<=15;i++) {
        T(704+i)=cursor;
        T(base+16+i)=(cursor<<16)|code;
        cursor+=T(base+i);
        code=(code+T(base+i))<<1;
    }
    [loop] for (i=0;i<size;i++) {
        uint n=T(start+i);
        if(n) {
            uint at=T(704+n);
            T(at)=i;
            T(704+n)=at+1;
        }
    }
}
uint symbol(uint base) {
    uint word=reversebits(peek());
    [loop] for (uint n=1;n<=15;n++) {
        uint meta=T(base+16+n);
        uint delta=(word>>(32-n))-(meta&65535);
        if (delta<T(base+n)) {
            bits+=n;
            return T((meta>>16)+delta);
        }
    }
    return 999;
}
bool trees(uint kind) {
    uint nl=288, nd=32, i;
    if(kind==1) {
        [loop] for(i=0;i<320;i++) T(i)=i<144?8:i<256?9:i<280?7:i<288?8:5;
    } else {
        nl=257+take(5);
        nd=1+take(5);
        uint nc=4+take(4);
        if(nl>286) return false;
        [loop] for(i=0;i<19;i++) T(i)=0;
        [loop] for(i=0;i<nc;i++) { uint len=take(3); T(order[i])=len; }
        build(0,19,640);
        uint prev=0;
        i=0;
        [loop] while(i<nl+nd) {
            uint token=symbol(640);
            if(token>18 || (token==16 && !i)) return false;
            uint count=1;
            if(token==16) count=3+take(2);
            if(token==17) count=3+take(3);
            if(token==18) count=11+take(7);
            if(token!=16) prev=token<16?token:0;
            if(i+count>nl+nd) return false;
            [loop] for(uint j=0;j<count;j++) { T(i)=prev; i++; }
        }
    }
    build(0,nl,640);
    build(nl,nd,672);
    return true;
}
void emitByte(uint v) {
    pending |= v<<((written&3)*8);
    written++;
    if((written&3)==0) {
        dst.Store(op+written-4,pending);
        pending=0;
    }
}
bool decode() {
    uint last=0;
    [loop] while(!last && bits<endBit) {
        last=take(1);
        uint kind=take(2);
        if(kind==3) return false;
        if(!kind) {
            bits=(bits+7)&~7u;
            uint n=take(16);
            uint inv=take(16);
            if(n+inv!=65535 || written+n>capacity) return false;
            [loop] for(uint i=0;i<n;i++) { uint v=take(8); emitByte(v); }
            continue;
        }
        if(!trees(kind)) return false;
        [loop] while(true) {
            if(bits>=endBit) return false;
            uint token=symbol(640);
            if(token==256) break;
            if(token>285 || written>=capacity) return false;
            if(token<256) { emitByte(token); continue; }
            uint run=lengths[token-257];
            if(token>=265 && token<285) run+=take((token-261)>>2);
            uint d=symbol(672);
            if(d>=30 || written+run>capacity) return false;
            uint dist=d+1;
            if(d>=4) {
                uint extra=(d>>1)-1;
                dist=1+((2+(d&1))<<extra)+take(extra);
            }
            if(dist>written) return false;
            [loop] for(uint j=0;j<run;j++) {
                uint at=written-dist;
                uint v=(at>>2)==(written>>2)?pending:dst.Load(op+(at&~3u));
                emitByte((v>>((at&3)*8))&255);
            }
        }
    }
    if(written&3) dst.Store(op+(written&~3u),pending);
    return last && written==capacity && ((bits+7)&~7u)==endBit;
}
[numthreads(8,1,1)]
void main(uint3 id : SV_DispatchThreadID, uint local : SV_GroupIndex) {
    lane=local;
    uint start=id.x*131088;
    ip=start+8;
    op=start+8;
    bits=16;
    endBit=(src.Load(start)-4)*8;
    capacity=src.Load(start+4);
    written=0;
    pending=0;
    bool ok=decode();
    dst.Store2(start,uint2(ok?1:0,written));
}
