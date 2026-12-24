// Offline listing previews from the player test suite. See README.md.
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const { crc32, deflateSync } = require('node:zlib');
const assert = require('node:assert/strict');

const TW = 512, TH = 1024;
const dir = path.resolve(__dirname, '../../target/preview');
const cover = process.argv[2] === 'cover';
assert(cover || process.argv[2] === 'shells', 'Use cover or shells');
const [W,H] = cover ? [1600,900] : [2023,1564];
const SS = 2, w = W * SS, h = H * SS;
const rgb = Buffer.alloc(w * h * 3);
const zbuf = new Float32Array(w * h).fill(-Infinity);

function geometry() {
    const load = name => fs.readFileSync(path.join(dir, name));
    const vb = load('mesh.vb'), ib = load('mesh.ib');
    assert.equal(vb.length, 0x7080);
    assert.equal(ib.length, 0x1ccc);
    assert.equal(vb.readUInt32LE(0x6c), 2, 'expected (x, up, out)');
    const uvHeader = vb.readUInt32LE(3 * 4);
    assert.equal(uvHeader & 255, 0x28);
    const uv = (uvHeader >>> 8) * 2;
    const vertexCount = (vb.length - 128) / 28;
    const decode = (axis, q) => vb.readFloatLE(96 + 4 * axis) + q * vb.readFloatLE(112 + 4 * axis);
    const vertices = Array.from({length: vertexCount}, (_, i) => {
        const off = 128 + 8 * i;
        const p = [decode(0, vb.readUIntLE(off + 1, 3)),
                   decode(1, vb[off] + 256 * vb.readUInt16LE(off + 4)),
                   decode(2, vb.readUInt16LE(off + 6)),
                   vb.readUInt16LE(uv + 4 * i) / 8192,
                   vb.readUInt16LE(uv + 4 * i + 2) / 8192];
        assert(p.every(Number.isFinite));
        return p;
    });
    const word = off => ib.readUInt32LE(off);
    const groups = word(0) & 0xffff, nt = word(4), np = word(8);
    assert.deepEqual([word(0) >>> 16, groups, nt, np], [0x8000, 10, 1200, 1200]);
    const triBase = 12 + 16 * groups, idsBase = triBase + 4 * nt;
    assert.equal(idsBase + 2 * np, ib.length);
    const triangles = [], seen = new Set(), used = new Set();
    let cursorT = 0, cursorP = 0;
    for (let group = 0; group < groups; group++) {
        const counts = word(12 + 16 * group), start = word(16 + 16 * group);
        const firstP = start & 65535, firstT = start >>> 16;
        const places = 1 + (counts & 127), count = 1 + ((counts >>> 7) & 127);
        assert.deepEqual([firstP, firstT], [cursorP, cursorT]);
        cursorP += places;
        cursorT += count;
        for (let t = firstT; t < cursorT; t++) {
            const packed = word(triBase + 4 * t);
            assert.equal(packed >>> 21, group);
            const ids = [0, 7, 14].map(shift => {
                const local = (packed >>> shift) & 127;
                assert(local < places, 'meshlet-local index out of bounds');
                const id = ib.readUInt16LE(idsBase + 2 * (firstP + local));
                assert(id < vertexCount, 'vertex out of bounds');
                return id;
            });
            if (new Set(ids).size < 3 || seen.has(ids.join(','))) continue;
            seen.add(ids.join(','));
            triangles.push(ids);
            for (const id of ids) used.add(id);
        }
    }
    assert.deepEqual([cursorT, cursorP], [nt, np]);
    const bounds = [0, 1, 2, 3, 4].map(i => {
        const values = Array.from(used, id => vertices[id][i]);
        return [Math.min(...values), Math.max(...values)];
    });
    console.log( { groups, triangles: triangles.length, vertices: used.size });
    for (const [lo, hi] of bounds.slice(3)) assert(lo >= 0 && hi <= 1, 'UV outside atlas');
    const center = bounds.map(([lo, hi]) => (lo + hi) / 2);


    function view(id, xTarget, yTarget, height, yaw = 0, pitch = 0) {
    const tex = load('palette-' + id + '.rgba');
    assert.equal(tex.length, TW * TH * 4);
    const scale = SS * height / (bounds[1][1] - bounds[1][0]);
    const perspective = Boolean(yaw || pitch);
    // Linear filtering at texel centres with clamped edges. The display is
    // emissive, so the only colours on the model are those in the raw texture.
    function sample(index, u, v) {
        const x = Math.max(0, Math.min(TW - 1.001, u * TW - 0.5));
        const y = Math.max(0, Math.min(TH - 1.001, v * TH - 0.5));
        const i = (Math.floor(y) * TW + Math.floor(x)) * 4;
        const dx = x % 1, dy = y % 1;
        for (let c = 0; c < 3; c++) {
            const k = i + c, j = k + 4 * TW;
            const a = tex[k] * (1 - dx) + tex[k + 4] * dx;
            const b = tex[j] * (1 - dx) + tex[j + 4] * dx;
            rgb[index * 3 + c] = Math.round(a * (1 - dy) + b * dy);
        }
    }


        const sy = Math.sin(yaw), cy = Math.cos(yaw), sp = Math.sin(pitch), cp = Math.cos(pitch);
        const points = vertices.map(([x, y, z, u, v]) => {
            x -= center[0]; y -= center[1]; z -= center[2];
            const rx = cy*x + sy*z, rz = cy*z - sy*x;
            const ry = cp*y - sp*rz, out = sp*y + cp*rz;
            const q = perspective ? 1 / (1 - out / 0.49) : 1;
            return {x:xTarget*SS + scale*rx*q, y:yTarget*SS - scale*ry*q, z:out*q, q, u:u*q, v:v*q};
        });
        let visible = 0;
        for (const ids of triangles) {
            const [a, b, c] = ids.map(id => points[id]);
            const bx = b.x - a.x, by = b.y - a.y, cx = c.x - a.x, cy = c.y - a.y;
            const area = bx * cy - by * cx;
            if (area >= -1e-7) continue;  // +out faces are clockwise after flipping screen y.
            visible++;
            const x0 = Math.floor(Math.min(a.x,b.x,c.x)), x1 = Math.ceil(Math.max(a.x,b.x,c.x));
            const y0 = Math.floor(Math.min(a.y,b.y,c.y)), y1 = Math.ceil(Math.max(a.y,b.y,c.y));
            assert(x0 >= 0 && y0 >= 0 && x1 <= w && y1 <= h, 'clipped model');
            for (let y = y0; y < y1; y++) for (let x = x0; x < x1; x++) {
                const dx = x + 0.5 - a.x, dy = y + 0.5 - a.y;
                const B = (dx * cy - dy * cx) / area, C = (bx * dy - by * dx) / area;
                const A = 1 - B - C;
                if (A < -1e-7 || B < -1e-7 || C < -1e-7) continue;
                const pixel = y * w + x, q = a.q*A + b.q*B + c.q*C;
                const d = (a.z*A + b.z*B + c.z*C) / q;
                if (d <= zbuf[pixel]) continue;
                zbuf[pixel] = d;
                sample(pixel, (a.u*A + b.u*B + c.u*C)/q, (a.v*A + b.v*B + c.v*C)/q);
            }
        }

        assert(visible > 0, 'empty model');
    }
    return view;
}


// Tiny TrueType outline reader for the simple Latin labels. The only font
// files used are the local system fonts. No screenshot or image input.
function font(name) {
    const f = fs.readFileSync(path.join(process.env.WINDIR || 'C:\\Windows', 'Fonts', name+'.ttf'));
    const u = p => f.readUInt16BE(p), s = p => f.readInt16BE(p), d = p => f.readUInt32BE(p);
    const tables = {};
    for (let p = 12; p < 12 + 16*u(4); p+=16) tables[f.toString('ascii', p, p+4)] = d(p+8);
    const {head, loca, hhea, hmtx, cmap, glyf} = tables;
    const units = u(head+18);
    const loc = i => glyf + (s(head+50) ? d(loca+4*i) : 2*u(loca+2*i));
    const advance = i => u(hmtx+4*Math.min(i, u(hhea+34)-1));
    const map = Array.from({length:u(cmap+2)}, (_,i)=>cmap+d(cmap+8+8*i)).find(m=>u(m)===4);
    const n = u(map+6)/2;
    function glyph(c) {
        const key = c.charCodeAt(0);
        let p = map+14;
        while (u(p)<key) p+=2;
        const start = u(p+2*n+2), delta = s(p+4*n+2);
        const j = p+6*n+2, offset = u(j);
        return ((offset ? u(j+offset+2*(key-start)) : key)+delta) & 65535;
    }
    function contours(i) {
        let p = loc(i);
        if (p===loc(i+1)) return [];
        const count = s(p);
        assert(count>0, 'compound glyph not supported');
        const ends = Array.from({length:count}, (_,k)=>u(p+10+2*k));
        p+=10+2*count;
        p+=2+u(p);
        const flags = [];
        while (flags.length<=ends.at(-1)) {
            const flag = f[p++];
            const r = flag & 8 ? f[p++] : 0;
            for (let j=0;j<=r;j++) flags.push(flag);
        }
        function coords(short, same) {
            let a=0;
            return flags.map(flag=>{
                if (flag & short) a += (flag & same ? 1 : -1)*f[p++];
                else if (!(flag & same)) {a+=s(p); p+=2;}
                return a;
            });
        }
        const xx=coords(2,16), yy=coords(4,32);
        return ends.map((end,k)=>{
            const a=[];
            const start=k ? ends[k-1]+1 : 0;
            for(let i=start;i<=end;i++) {
                const j=i===end?start:i+1;
                a.push([xx[i],yy[i],flags[i]&1]);
                if (!(flags[i]&1 || flags[j]&1)) a.push([(xx[i]+xx[j])/2,(yy[i]+yy[j])/2,1]);
            }
            if(!a[0][2]) a.unshift(a.pop());
            a.push(a[0]);
            const path=[a[0]];
            for(let i=1;i<a.length;i++){
                const [x,y,on]=a[i];
                if(on) {path.push([x,y]);continue;}
                const b=a[i-1], c=a[++i];
                for(let j=1;j<=8;j++){
                    const t=j/8,r=1-t;
                    path.push([b[0]*r*r+2*r*t*x+c[0]*t*t,b[1]*r*r+2*r*t*y+c[1]*t*t]);
                }
            }
            return path;
        });
    }
    return function label(str,x,baseline,px,color,align='center') {
        const scale=SS*px/units;
        const ids=Array.from(str,glyph), width=ids.reduce((sum,i)=>sum+advance(i),0)*scale;
        x=x*SS-(align==='left'?0:align==='right'?width:width/2);
        for (const id of ids) {
            const rows = new Map();
            for (const contour of contours(id)) {
                const edges=contour.map(([a,b])=>[x+a*scale,baseline*SS-b*scale]);
                for(let i=1;i<edges.length;i++){
                    const [x0,y0]=edges[i-1],[x1,y1]=edges[i];
                    for(let y=Math.ceil(Math.min(y0,y1)-.5); y+.5<Math.max(y0,y1);y++){
                        const a=rows.get(y)||[];
                        a.push(x0+(x1-x0)*(y+.5-y0)/(y1-y0));
                        rows.set(y,a);
                    }
                }
            }
            for(const [y,cross] of rows){
                cross.sort((a,b)=>a-b);
                for(let k=0;k<cross.length;k+=2){
                    for(let x=Math.ceil(cross[k]-.5);x+.5<cross[k+1];x++) rgb.writeUIntBE(color,(y*w+x)*3,3);
                }
            }
            x+=advance(id)*scale;
        }
    };
}

function rect(x,y,width,height,color) {
    const row=Buffer.alloc(width*SS*3);
    for(let i=0; i<row.length; i+=3) row.writeUIntBE(color,i,3);
    for(let j=y*SS;j<(y+height)*SS;j++) row.copy(rgb,(j*w+x*SS)*3);
}


// Preserve menu order so users can step between neighbouring colours.
const model=geometry(), bold=font('seguisb'), regular=font('segoeui');
if (cover) {
    const ink=0xfef5ff, muted=0xff9fc6;
    rect(0,0,W,H,0x191322);
    bold('GameDeVIce',70,101,60,ink,'left');
    regular('Windows   /   VODKA + LMB',W-70,96,34,muted,'right');
    rect(70,143,W-140,2,0x54374f);
    model(11,328,484,561,0.38,-0.06);
    model(0,800,479,595,0,0);
    model(8,1272,484,561,-0.38,-0.06);
    bold('Charcoal',328,840,32,ink);
    bold('Atomic Purple',800,840,32,ink);
    bold('Gold',1272,840,32,ink);
} else {
    const ink=0x151821, muted=0x4f5a6f, rule=0xc6cbd2;
    rect(0,0,W,H,0xf4f5f7);
    rect(56,107,W-112,2,ink);
    bold('Game DeVIce',56,73,46,ink,'left');
    regular('21 shell colours',W-56,72,34,muted,'right');
    const names=["Atomic Purple","Grape","Berry","Teal","Dandelion","Kiwi","Ice Blue","Midnight Blue","Gold","Silver","Classic Grey","Charcoal","White","Cherry Red","Orange","Pink","Mint","Forest Green","Royal Blue","Chocolate","Black"];
    for (let row=0; row<3; row++) {
        const y=155+row*474;
        if(row) rect(56,y-33,W-112,1,rule);
        for(let col=0;col<7;col++){
            const id=row*7+col;
            const x=W/2+(col-3)*280;
            model(id,x,y+179,358);
            bold(names[id],x,y+406,28,ink);
        }
    }

}

function chunk(name, payload) {
    const data = Buffer.alloc(12 + payload.length);
    data.writeUInt32BE(payload.length);
    data.write(name, 4, 4, 'ascii');
    payload.copy(data, 8);
    data.writeUInt32BE(crc32(data.subarray(4, -4)), data.length - 4);
    return data;
}
const raw = Buffer.alloc(H * (1 + W * 3));
for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
    const k = 6 * (y * w + x), dst = y * (1 + W * 3) + 1 + 3 * x;
    for (let i = k, c = 0; c < 3; i++, c++) {
        raw[dst + c] = (rgb[i] + rgb[i+3] + rgb[i+3*w] + rgb[i+3*w+3] + 2) >> 2;
    }
}
const header = Buffer.alloc(13);
header.writeUInt32BE(W); header.writeUInt32BE(H, 4); header[8] = 8; header[9] = 2;
fs.writeFileSync(path.join(dir, cover ? 'GameDeVIce-Windows.png' : 'GameDeVIce-Shells.png'), Buffer.concat([
    Buffer.from('89504e470d0a1a0a', 'hex'), chunk('IHDR', header),
    chunk('IDAT', deflateSync(raw)), chunk('IEND', Buffer.alloc(0))
]));
