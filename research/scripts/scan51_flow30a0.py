import pefile, struct
from capstone import Cs, CS_ARCH_X86, CS_MODE_32
DLL = "/home/z/my-project/engine206/$_6_/xeyezHal.dll"
data = open(DLL,"rb").read()
pe = pefile.PE(data=data, fast_load=True)
base = pe.OPTIONAL_HEADER.ImageBase
secs = [(s.VirtualAddress, s.VirtualAddress+max(s.Misc_VirtualSize,s.SizeOfRawData), s.PointerToRawData, s.get_data()) for s in pe.sections]
md = Cs(CS_ARCH_X86, CS_MODE_32)
sites = []
for s in pe.sections:
    va, d = s.VirtualAddress, s.get_data()
    for i in range(len(d)-5):
        if d[i] == 0xE8:
            rel = struct.unpack("<i", d[i+1:i+5])[0]
            if va + i + 5 + rel == 0x30a0:
                sites.append(va+i)
print(len(sites), "call sites to 0x30a0 (p2 flow)")
for rva in sorted(sites):
    # disasm backwards: decode from rva-40
    for sv, end, raw, d2 in secs:
        if sv <= rva < end:
            code = d2[rva-sv-40: rva-sv+5]
            break
    pushes = []
    for ins in md.disasm(code, base+rva-40):
        if ins.mnemonic == "push":
            v = ins.op_str
            if v.startswith("0x"): pushes.append(f"{int(v,16):#x}")
            else: pushes.append(v)
        if ins.address - base == rva: break
    print(f"  {rva:#08x}: pushes before: {pushes[-10:]}")
