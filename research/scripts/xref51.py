import pefile, struct
DLL = "/home/z/my-project/engine206/$_6_/xeyezHal.dll"
data = open(DLL, "rb").read()
pe = pefile.PE(data=data, fast_load=True)
base = pe.OPTIONAL_HEADER.ImageBase
targets = {0x13060: "flash_0x13060", 0xaea0: "startflow_p2_0xaea0", 0x6df0: "open_0x6df0",
           0x4860: "bigcfg_0x4860", 0x6a50: "cfg5_0x6a50", 0x6860: "cfg6_0x6860",
           0x10040: "fpga_dl_0x10040", 0xb380: "flow_open", 0x14ba0: "DownLoadFpga_dispatch",
           0x13b70: "open_machine_p1_0x13b70", 0xd570: "SendFpgaCode"}
hits = []
for s in pe.sections:
    va = s.VirtualAddress
    d = s.get_data()
    for i in range(len(d) - 5):
        op = d[i]
        if op in (0xE8, 0xE9):
            rel = struct.unpack("<i", d[i+1:i+5])[0]
            t = va + i + 5 + rel
            if t in targets:
                hits.append((va + i, "call" if op == 0xE8 else "jmp", targets[t]))
for h in sorted(hits):
    print(f"RVA {h[0]:#08x}  {h[1]}  {h[2]}")
print(len(hits), "hits")
