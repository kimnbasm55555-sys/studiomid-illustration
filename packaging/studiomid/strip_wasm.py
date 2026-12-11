"""wasm 파일에서 이름표(name)·디버그 정보만 떼어 냄 (실행에는 필요 없음). 섹션별 크기도 출력."""
import sys
def leb(b, i):
    r = s = 0
    while True:
        x = b[i]; i += 1; r |= (x & 0x7f) << s; s += 7
        if x < 0x80: return r, i
for p in sys.argv[1:]:
    d = open(p, 'rb').read(); out = bytearray(d[:8]); i = 8; sizes = {}
    while i < len(d):
        s0 = i; sid = d[i]; i += 1; n, i = leb(d, i); end = i + n; name = f'sec{sid}'
        if sid == 0:
            ln, j = leb(d, i); name = d[j:j + ln].decode(errors='replace')
        sizes[name] = sizes.get(name, 0) + n
        if not (sid == 0 and (name == 'name' or name.startswith('.debug'))): out += d[s0:end]
        i = end
    open(p, 'wb').write(out)
    print(p, f'{len(d)/1e6:.1f}MB -> {len(out)/1e6:.1f}MB', {k: round(v / 1e6, 1) for k, v in sorted(sizes.items(), key=lambda x: -x[1])[:5]})
