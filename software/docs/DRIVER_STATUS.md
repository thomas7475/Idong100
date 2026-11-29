# DRIVER_STATUS.md - how far the Rust driver is, what is missing

Turn 53, 2026-11-29. **The T15 bench FAIL was a PARSER BUG, and the
failure carries the first live evidence of the idle `0x0205` answer
form.** The user's bench (after a fresh flash replay: readback matched
21,411 B, re-enum 0471:2500, version "2619", identity + calibration
intact) PASSED steps 1-5 - enumerate, identity, the full vendor
register phase + poll cycle 6/6, and `0x0005` GET_CAL_INFO_START
answered - then [6/7] failed on blob 1 with
`protocol error: unexpected frame type 517 (expected 517)`. A
self-contradictory message by construction: `read_until_reply` accepts
only `f.reply && f.cmd == cmd`, so a same-cmd frame with the reply
flag CLEAR hit the error arm printing `kind == expected` - the device
DID answer the idle blob poll, the reader just refused its own
expected type and dropped the bytes. The re-read of cap7 also kills a
turn-51 claim: the histogram has ZERO `0x0205` exchanges - the idle
steady state is `0x000d`+`0x040f` pairs plus `0x0005` every ~10 s;
the vendor polls the blob read only while an app consumes (the
ThirdLens capture, 2,963 exchanges). So the bare-ack form (reply flag
clear on a `0x0205` answer) was never observed in any capture - our
own idle poll produced its first live sighting. THE FIX: the blob poll
path (`poll_stream`/`poll_stream_raw`) now accepts ANY same-cmd frame
(`read_until_reply_lenient`), `StreamPollState::parse_lenient` decodes
what is there (the idle bytes stay unknown until the next run dumps
them - the bench now saves the bare frame byte-exact too), and
`StreamPollState` gained the REAL code byte (`body[1]`; the bench used
to print `aux[0]` as "code"). Every other command keeps the strict
rule but names the shape precisely:
`ProtocolError::BareAck { cmd, flags, body_len }`. 174 tests green
with usb (163 without; +4: the bare-ack accept, the unknown-flag
keeper, the strict BareAck name, the wrong-cmd BadType guard), nightly
fmt clean, examples warning-free. NEXT BENCH: rerun
`cargo run --features usb --example records -- --cmos --frames 10` -
the idle answer's flags/body get dumped (the first bytes of that form
anywhere), then T16: the A/B with a video session running at the same
time (the vendor only SAW live records while consuming them).

Turn 51, 2026-11-29. **T14 DECIDED, the platform decode settles the
whole ladder: this unit is 2nd-GENERATION hardware, the vendor never
downloads the bitstream to it, and the marker records flow as 64-B
`0x0205` blob reads on the session plane - not the EP 0x83/0x03 PU/OD
plane at all.** The T14 bench ([4/7] FAIL: a byte-exact
FPGA_DOWNLOAD_START meeting total silence) triggered the re-decode:
xeyezHal.dll auto-detects the hardware generation from the USB PID on
EVERY exported call (`0x17090` -> `0x16dd0`: `vid_0471&pid_2500` ->
5, `2600` -> 4, `2100` -> 3, `0668` -> 2, `0666` -> 1; the getter
`0x17010` maps 1..3 = Gen 1, >= 4 = Gen 2), and the dispatch is
radical: Gen 1 runs the full open machine @0x13b70 (flash check,
bitstream download, ChipIDVerify, CMOS/FPGA/LED tables), Gen 2 runs
the flow @0xaea0 with **`DownLoadFpga` = a no-op returning success**
(`mov eax, 1; ret` @0x14bdd). The wire proof is in cap7 itself - the
turn-50 "run1 has zero bulk-out" check had USBPcap's transfer codes
swapped (BULK = 3, not 1); re-decoded, cap7 contains THREE complete
vendor connect cycles (t=46/216/257: version poll -> flash ->
per-sensor CMOS_CFG `0x0004`/`0x0104`/`0x0204`/`0x0404` -> FPGA_CFG
`0x0003`/`0x0103`/`0x0203`/`0x0303` -> `0x0005` -> `0x0008`) with
ZERO bitstream bytes and zero EP 0x83 traffic. The FPGA is configured
from an on-board PROM - video streams with no host download (runs
7-14). Three turn-50 conclusions die here: no bitstream on this unit,
the ens_code.ldr cold machine + the PU/OD plane are Gen-1 paths, and
the `0x0002` command is simply not implemented by the 2619 firmware
(the T14 silence). The GEN-2 RECORD PATH was under our nose:
`0x0205` - our "stream poll" - is `GetBlobData` (p2 impls
@0x7c00-0x8500, 64-B records, the vendor data thread reads it at
USBComFPS = 35), opened by `0x0005` GET_CAL_INFO_START
(`GetBlobBegin` @0x8870, the `_InitBlobUpload` step of turn 33); the
turn-35 ThirdLens capture holds 2,963 of them WITH live records. Also
this turn: the DONE frame of the Gen-1 bitstream decode corrected
(pushes re-read: flags byte 1 at +4, trailing word 0 - `7f 55 02 01 01
00 00 00`), the register-phase constants verified byte-identical to
the vendor's table files (`30fps_Global_0316_Cmos.txt` ==
CMOS_TABLE_56+24, `30fps_1/30fps_Global_blob_1LED.dat` ==
CMOS_REG8_CHUNKS, both extracted from `xeyez_Lobby.dat`), and
`init_cmos` rewritten to the full vendor shape (BOTH sensors framed
`0x0004..0x0404`, the FPGA table framed `0x0003..0x0303`, all writes
then all readbacks - 26 writes, the old form sent one sensor with no
framing). NEW: `Platform::{Gen1, Gen2}` + `from_pid`
(protocol::mod), `RuntimeSession::{blob_begin, poll_stream_raw}` +
`Session::{wrap, blob_begin, poll_stream_raw}`, the command constants
renamed to their vendor semantics (CMD_CMOS_CFG_START/END,
CMD_FPGA_CFG_START, CMD_BLOB_BEGIN/DATA, CMD_STATE_QUERY, CMD_LED_040F
- the old "poll" names were fragments of the register phase), and the
records bench is now the T15 platform-aware flow: [4/7] decodes the
platform from the PID and SKIPS the bitstream on Gen-2 (`--fpga`
forces, `--fpga-only`), [5/7] probes `0x0005` + `0x0205` blob records
at the 35-ms cadence with raw dumps, the ENS/EP-0x83 plane stays
behind `--ens` for a Gen-1 unit. Run 14 (video) re-confirmed the video
plane on the same unit (3 frames, chA sd 59 real image, chB 127.6-131
flat - the known shape). 170 tests green both feature states (+4:
platform decode, blob frames, the raw-record keeper, the
vendor-framing init), nightly fmt clean, examples warning-free both
states. NEXT BENCH (T15): `cargo run --features usb --example records
-- --cmos --frames 10` - if all records answer code 00, T16 is the A/B
with a video session running at the same time.

Turn 50, 2026-11-28. **The T13 startup-begin failure researched and
fixed: `A_a_v4.4_BG0313.bit` is the FPGA bitstream, the vendor
downloads it on every device open, and our driver never did.** The
T13 bench failed at the cold machine's state 1 (`vendor -2: Rx DEVICE
ID Msg Err`) with steps 1-3 PASS. This turn decoded, from
xeyezHal.dll v2.6.0.6 (`research/idong100/agents/22-turn50/`):
`xEyeUsb.ini [Config] BitFile=A_a_v4.4_BG0313.bit` (the same section
`NeedHandleMatch` lives in) is read by the xEyeUSB manager init
(@0x50e0) and handed to `xeyezHal_SetFpgaFile`; `xeyezHal_StartFlow`
(@0x16300 -> the open state machine @0x13b70) then runs - Init,
SetCmosIndex/CmosTable/FpgaTable (dirty-flag gated), the 8051 flash
update (platform != 1, observed on the wire since turn 32), **step 3
`DownLoadFpga` - UNCONDITIONAL on every StartFlow** - ChipIDVerify,
CMOS_CFG (the CMOS register tables our --cmos already replays),
FPGA_CFG (FPGA register tables - NOT yet in the driver), LensRead,
LED tables (also not yet). The bit file: 235,930 B, Xilinx
**Spartan-3A XC3S400A** (`work_top.ncd;HW_TIMEOUT=FALSE`,
3s400aft256, 2010/04/06), byte-identical in v2.5.0.7 and v2.6.0.6,
SHA-pinned in the repo since turn 40. The download wire (session
plane EP 0x02/0x82 - the same pair the whole 7F 55 session uses):
START `7f 55 02 00...` -> QUERY_CFG `7f 55 02 01...` -> announce
`7f 55 02 02 00 00 00 04` + size BE u32 (12 B) -> the WHOLE file
**bit-reversed** (`u8::reverse_bits`, the vendor's literal shift
chain) in RAW <=64 KiB bulk writes with NO replies -> END `7f 55 02
03...` -> DONE `7f 55 02 01 00 00 00 01`; every reply 8 B, ack 01
@+4; vendor codes -10000/-10015/-10014/-10013/-10012. The FPGA
configuration is VOLATILE - the vendor re-downloads it on every
open - and until it is loaded the DSP behind the FPGA never answers:
that IS the T13 state-1 timeout. The turn-32 "no FPGA upload exists
on the wire" was a false negative - every capture started AFTER
`McuManager25::connect` had already run the download. NEW in the
crate: `protocol::fpga::{fpga_step_frame, fpga_send_announce,
fpga_bit_reverse, FpgaDownload, FpgaDownloadReport}` over
`Transport`, the replay test `src/tests/fpga_replay.rs` (byte-exact
happy path, 64 KiB chunking, the vendor-chain bit-reversal pin over
all 256 byte values, the four failure codes), and the records bench
now 7 steps: [4/7] the FPGA download with `--cmos` (`--no-fpga`
skips, `--fpga-only` runs just the download), then probe -> cold/hot
start -> the record loop. Also fixed from the T13 output: the ENS
state-1 error now CARRIES ITS CAUSE (silence `Short{64,0}` vs a
wrong-frame answer `BadType{..}` - the old message flattened both to
"vendor -2"). Bonus decode: the usbCom PRE-LOOP @0x114c0 (turn 49
missed it) - waits for the record stream (100 x 500 ms), ACKs the
first two records, then sends **PU 0x7FF / OD 0x7EE** ("Reset DSP",
6 tries) before usbCom starts. 166 tests green both feature states
(+8: fpga_replay), nightly fmt clean, examples warning-free both
states. NEXT BENCH (T14): `cargo run --features usb --example
records -- --cmos --frames 10` - [4/7] decides the FPGA decode, [6/7]
decides whether the DSP answers once the FPGA is up.

Turn 49, 2026-11-28. **P3b: the `ens_code.ldr` upload decoded and
implemented - the capture ask is retired.** The T12 bench (user turn
48/49) returned VERDICT B (silence on EP 0x83 after the session init),
which under the old plan made "one capture with the kit-37 unlocked
app in a running game" the last unpinned wire format. Instead the
format was pinned STATICALLY this turn, from the vendor stack itself:
the v2.6.0.6 engine DLLs re-extracted from `xeyez_Lobby.dat`
(byte-verified against the turn-12 manifest) and the missing pieces
disassembled (`research/idong100/agents/21-turn49/FINDINGS.md`):
**the cold machine** `0xf790` - a linear 8-state driver (jmp table
@0xf940, per-state retry, 50 ms pacing, the progress flag at
0x1001cbb0) whose state handlers' own GBK logs name every phase -
startup-begin (PU 1 -> OD 1), code-load (the `ens_code.ldr` upload: PU
2 {size, CRC32} -> OD 2 -> ceil(size/64) RAW 64-B chunks -> OD 3 with
word 0xF), a skip, pairing-select (OD 5 -> PU 0x25/0x26 per
`NeedHandleMatch`), ID & version (PU 0x8001 -> OD 1: 32-B ID + 8-B
version -> `setDeviceID`), the pairing/link loop (OD 0xFFF/4 -> PU
0xFFE/4 with reply words 0x11/3/0xFF/9; sub 8 exits) and lens params
(OD 6, 128 B -> PU 6; usbCom then `SetLensParam(ens+8, 0x78)`);
**the hot start** `0x10640`+`0x10900` - the "probe" is a hot-start
detector: 3 record cycles (2 ACKs), then PU 0x10 -> OD 0x10 (lens) ->
PU 0x9001 -> OD 0x9001 (DID); **the checksum** - `crc.dll!GenerateCRC32`:
the reflected 0xEDB88320 table with a hybrid MSB-style update, init 0,
no final xor ("123456789" -> 0x4D3A139E; the shipped ldr -> 0x63EAA8CA).
NEW in the crate: `protocol::ens::{RecordIo, StartupOutcome, ColdStart,
HotStart, crc32_ens, pu_frame, pu_codeload_announce, codeload_chunks,
OdFrame}` + the `RecordIo` impls for `UsbTransport` (usb) and
`MockTransport`, the replay test `src/tests/ens_replay.rs` (byte-exact
cold start incl. the pairing loop, match-off, the CRC-verdict failure
mapped to the vendor -11, the full hot start, probe silence), and the
records example now runs the whole T13 flow: probe -> hot/cold start
(the shipped SHA-256-pinned ldr; `--no-ldr` keeps the old read-only
T12 behavior, `--no-match` mirrors NeedHandleMatch=0) -> the record
handshake loop. 158 tests green both feature states (+9: 4 ens unit +
5 ens_replay), nightly fmt clean, examples warning-free both states.
NEXT BENCH: `cargo run --features usb --example records -- --cmos`
(the T13 run decides everything the capture would have).

Turn 48, 2026-11-27. Two things closed this turn. (1) The PTS
tick-rate question - open since turn 44 - is MEASURED: run 13, the
first clean T11 bench (`--iso --cmos --rate 300 --recover`, 300
frames, 3 sessions, 0 payload errors), pinned the device clock at
**48 MHz** (summed per-session PTS span 615,360,000 ticks over 297
deltas vs 12.8 s measured active wall span - 0.2% at 48 MHz,
impossible at 15.36 or 44.1 MHz; 1,920,000 ticks = 40.0 ms = 25 fps
nominal; skips quantize at 480,000 ticks = 10 ms: the run's deltas
were only 1.92M x246 / 2.4M x8 / 2.88M x43; session 1 undisturbed:
110/110 deltas exactly 1,920,000). The old 15.36 MHz was a
golden-capture window artifact; `DEVICE_CLOCK_HZ` = 48,000,000 +
`PTS_SKIP_QUANTUM` = 480,000 since this turn, the example's
tick-rate cross-check now divides the actual summed PTS span by the
active wall span (the old (frames-1) x PTS_PER_FRAME form read a
bogus 44.85 MHz on run 13 itself), and the test pins the run-13
numbers. (2) **P4 started: the ROS 2 adapter's pure data layer**
(`src/ros/`, all of it testable with plain `cargo test`, no rclrs,
no hardware): `params` (draft table 5: the RosParams model, validate,
the per-frame TrackingConfig snapshot, and the params.yaml parser
whose defaults are pinned to the launch file by test), `lifecycle`
(draft 5.3: the four states + six transitions as a total function,
the `~/transition` service core), `pubsub` (draft table 4 / 5.1: the
six-interface surface with QoS, the field-for-field message shapes
+ the core->msg converters incl. the live quality gate, the
handle-event codes), `diagnostics` (draft table 4: the vendor
RingSize=200 traffic-light window with the Green=20/Yellow=35
thresholds as fractions, the publish_hz_min degraded-link floor
measured over the trailing second, the 500-ms stall timeout,
DiagnosticsReport + the diagnostic_msgs key/value array), `node`
(draft 5.2: the executor-side drain/convert/stamp core - NodeCore,
TimeRefPair for /idong/time_ref, the live parameter reapply, the
host-assigned event sequence). `idong_msgs/Marker.msg` drops the
stale `age` field (turn 46 proved record +0x18 is z, not an age
gate) so the .msg and the pure struct mirror each other
field-for-field. What remains for P4: only the rclrs GLUE
(idong-ros2's lib.rs/node.rs - declare parameters, create the six
interfaces, run the executor loop that calls NodeCore) and a ROS
install to build it against. 149 tests green both feature states
(+24: params 5, lifecycle 4, pubsub 5, diagnostics 6, node 4),
nightly fmt clean, examples warning-free both states.

Turn 47, 2026-11-27. The turn-46 state stands (the protocol fully
decoded, the record plane on EP 0x83/0x03, open item #4 resolved).
This turn is the run-11 bench post-mortem + the video-pipeline fixes
it demanded: the `--rate 300 --recover` hand-cover run delivered 255
frames across 9 self-reboots with recovery working 8/9 - but its own
rate table exposed that the turn-45 "measure-first" promise was only
half-implemented (`--rate` parsed its flag and never used it, PNG +
stats per frame never left the reap thread, 4-URB ring = 4 ms of ISO
buffer -> 86.8% of the device's frames never arrived), three summary
accounting bugs (host-wall-rate divided total frames by the last
session's span; device-rate divided delivered by a PTS span with
reboot gaps inside; the drop counter counted the reboot gaps), and a
udev permission race on the 9th bootloader re-enumeration that ended
the run at 255/300. All fixed: per-frame work moved to a frame
WORKER thread (both backends), `--ring N` (default 16 URBs), the
in-ring 0x0205 polls replaced by one pre-flight poll (the device
never answers mid-stream; each unanswered poll starved the ring ~3
s), honest per-session rate accounting + the implied-PTS-tick
cross-check (15.36 vs 48 MHz - the open tick-rate question), `--save
N` + the offline `--analyze DIR` channel analysis (the hand-cover
run's verdict: channel A a real image sweeping mean 6..153, channel B
flat at 127.3 +- 6.4 - no image; `protocol::video::channel_report`
with the row-structure + correlation evidence). 125 tests green,
both feature states, nightly fmt clean.

Turn 46, 2026-11-27. The one-file answer to "how far are we, what is
left". Status line: **the protocol is fully decoded - including the
last open plane: turn 46 decoded the marker/record stream from the
vendor stack (xEyeUSB.dll `usbCom` worker + the `ens` subsystem,
re-extracted from `xeyez_Lobby.dat` and disassembled - full evidence:
`research/idong100/agents/20-turn46/FINDINGS.md`). The record plane is
a THIRD protocol layer: the PU/OD framing on the second MI_04 bulk
pair **EP 0x83 IN / EP 0x03 OUT** (EasyUSB pipe calibration: the 7F 55
session = write pipe 0 / read pipe 1 = the USBPcap-proven EP
0x02/0x82, so usbCom's read pipe 2 / write pipe 3 are 0x83/0x03 - the
"unused" endpoints of every capture). The device announces each
record with a 64-B OD **type-0xF0** frame on EP 0x83, the host reads
the **640-B raw record** (OD magic trailer @+0x27C, status byte
@+0x25C) and answers with a 64-B PU **type-7** ACK on EP 0x03 whose
payload the vendor classifier computes from the PREVIOUS record.
Open item #4 is RESOLVED (`TransUSB2Pipe` @RVA 0x25e0 + the
best-marker loop of `GetADataFromUSB`: **x/y/z f64 @ slot
+0x08/+0x10/+0x18, quality i32 @ +0x24, smallest z = the active
marker**) - and the deeper finding: the x/y/z are HOST-computed
(`classifying.dll!ClassifyAndTrack` classifies the 640-B blob record;
the marker record is a host-side structure). What starts the stream:
a startup probe (read 64 B from EP 0x83 x 10 @ 100 ms, expect
0xF0 - `0x10640`) - if nothing answers, the vendor runs the
`ens_code.ldr` upload state machine on the SAME pair first (the PU/OD
traffic never seen in any capture, because the license gates kept the
app out of the game state). The T12 bench example makes this decidable
in ONE command: `cargo run --features usb --example records --
--cmos`. 119 tests green, both feature states, nightly fmt clean.**
Everything else stands as of turn 45: T1-T10 all PASS (the bench
ladder complete, `--recover` absorbs the 31-157 s self-reboot), the
video backends promoted into the crate, P2.6's `--rate N` measures
the fps question cleanly (the turn-44 2.1-fps gap was our own ring
starvation). What remains: the T11 rate run + the T12 record-plane
verdict (both are one-command bench runs), the `ens_code.ldr` wire
bytes IF T12 says the stream needs the runtime upload (one kit-37
game capture pins them), and P4 ROS 2 (needs a ROS install).**

## The short version

| Layer | Status |
| --- | --- |
| Wire protocol (boot flash, session, EEPROM, CMOS, stream poll, UVC video) | DONE - byte-pinned from 5 captures, turn 32/33/35 |
| P1 pure core (frames, records, calibration, boot + runtime framing, video assembler) | DONE - 111 tests green, no hardware needed |
| All-code-in-src/ layout (lib + src/examples/ + src/tests/ - turn 39) | DONE - explicit `[[example]]`/`[[test]]` path targets, commands unchanged |
| Repository layout (turn 40: `software/` = crate + `firmware/` + `idong-ros2` + `idong_msgs` + `docs/`) | DONE - the 24 vendor device files ship in `firmware/`, pinned by the `firmware_files` test; `flash_mcu` needs no `--hex` |
| Live bench run T1-T5 (turn 39: list/bringup/session_full --cmos) | PASS on the real sensor (Linux, rusb) |
| Live V4L2 probe T6 (turn 39) | uvcvideo binds 640x480 YUYV on MI_01 - sensor-match fix (sysfs hex parse) + the turn-41 run confirmed it live |
| Live calibration parse (T3) | fix ships this turn (payload vs wire-record parser - the "need 121, have 120" FAIL) |
| Session lifecycle incl. self-reboot recovery (`src/session.rs`) | DONE (core) |
| Reply-timeout fail-fast (`REPLY_EMPTY_BUDGET`, turn 38) | DONE - no more 17-min silent spins |
| P2.1 transport (rusb discovery + bulk I/O) | CODE DONE - never touched real hardware |
| Re-enumeration handling (`src/transport/reenum.rs`) | DECISION CORE DONE + unit-tested; rusb loop coded, untested on hardware |
| P2.2 live read-only bring-up (`src/examples/bringup.rs`) | LIVE PASS (T3, turn 39) - version 2619, device ID, codes read |
| P2.4 full-session test (`src/examples/session_full.rs`, turn 38) | LIVE PASS (T5 `--cmos`, turn 39) - register init + 6/6 polls |
| P2.5 Linux video bring-up (`src/examples/video.rs` + `src/transport/v4l2.rs` + `src/transport/v4l2_stream.rs`) | T6 PASS (turn 41); T7 PASS (turn 44, right after the T8 re-flash - the turn-41 EIO was state-dependent); the ioctl engine PROMOTED into the crate (turn 44) |
| P2.5b raw usbfs-ISO backend (`--iso`, `src/transport/usbfs.rs` + `src/transport/usbfs_iso.rs`) | T9 PASS (turn 44: 1281 payloads, 0 errors, frames per PTS) - the SET_INTERFACE fix held; the engine PROMOTED into the crate (turn 44) |
| Video frame assembly (`protocol::video::VideoAssembler`) | the turn-44 bench fixed the EOF order: the final payload's data belongs to its own frame (was: split into 612000 + 2400 B under one PTS); golden + bench-shape tests green |
| P2.4b self-reboot recovery (`video --recover`) | DONE (turn 44): wait bootloader landing -> re-flash the pinned image (ungated `FLASH_CONFIRMED` path) -> wait renum -> re-init -> resume; `session_full` points at it; turn 47: the bootloader/video-node opens RETRY through the fresh-node udev race (run 11: recovery worked 8/9, the 9th hit "Access denied" on the first open) |
| P2.6 rate measurement (`video --rate N`, turn 45/47) | **CLOSED (turn 48, run 13)**: 300 frames / 3 sessions / 0 payload errors; session 1 undisturbed 110/110 deltas EXACTLY 1,920,000 = flat 25 fps cadence; the device clock pinned at **48 MHz** (`DEVICE_CLOCK_HZ`), the 10-ms skip quantum pinned (`PTS_SKIP_QUANTUM` = 480,000); the negotiated 30 fps is an upper bound only |
| P2.3 8051 firmware upload (`src/examples/flash_mcu.rs`, turn 39) | ACCEPTED - T8 PASS x2 on the turn-41 bench (readback matched, launched, identity intact); `FLASH_CONFIRMED` = true since turn 42 |
| FPGA bring-up (`protocol::fpga`, turns 50/51) | DECODED (byte-exact, DONE frame corrected turn 51) + **GEN-1-ONLY**: `A_a_v4.4_BG0313.bit` (XC3S400A) downloaded over EP 0x02/0x82 by the Gen-1 open machine; on Gen-2 (this unit) the vendor's DownLoadFpga is a no-op returning success and the FPGA is configured from an on-board PROM - the T14 silence was the firmware ignoring the `0x0002` command; the bench gates it behind `--fpga`, the frame decode stays for a Gen-1 unit |
| Hardware platforms (turn 51) | DECODED + IMPLEMENTED: `Platform::from_pid` (0666/0668/2100 = Gen 1, 2600/2500 = Gen 2; the vendor `0x16dd0` PID table) - the records bench prints the decode and gates the Gen-1-only paths |
| Marker/3D record plane (P3a/P3b/P3c, turns 46/49/50/51) | **TWO PLANES, BOTH DECODED.** Gen 1 (this unit never uses it): PU/OD on EP 0x83/0x03 - type-0xF0 announce, 640-B raw record, type-7 ACK; x/y/z f64 @ slot +0x08/+0x10/+0x18, quality @+0x24, HOST-computed; the ENS cold machine `0xf790` + hot start + the usbCom pre-loop; available in the bench behind `--ens`. **Gen 2 (this unit's plane, turn 51): `0x0005` GET_CAL_INFO_START (GetBlobBegin) + 64-B `0x0205` blob records (GetBlobData, USBComFPS = 35 cadence) on the session plane** - the vendor's ThirdLens capture shows them live; T15 = the bench that decides, T16 the video A/B if records answer code 00 |
| P4 ROS 2 adapter - pure data layer (`src/ros/`, turn 48) | DONE + unit-tested (149 tests): params (model + params.yaml parser pinned to the launch file), lifecycle (state machine), pubsub (six interfaces + converters), diagnostics (window/floor/stall), node (drain/convert/stamp core) - all rclrs-free, hardware-free |
| P4 ROS 2 adapter - rclrs glue (`idong-ros2/src`) | REMAINING: lib.rs/node.rs wiring (declare params, create the six interfaces, the executor loop calling `NodeCore`) - needs a ROS 2 install to build against |

## Layout (turn 40: everything under `software/`)

The repository root holds `software/` (all driver code), `research/`
(the findings, analysis outputs and research scripts), `tools/` (the
Windows bench kits) and `deliverables/` (the PDF reports). Run every
cargo command from `software/`. Everything there is one crate - one
`Cargo.toml`, ALL code under `src/` (turn 39): the lib in `src/`, the
examples in `src/examples/`, the integration tests in `src/tests/`
(explicit path targets, so the commands are unchanged). The vendor
device files ship in `firmware/` (turn 40; `firmware/README.md`), and
`idong-ros2` / `idong_msgs` are the two colcon packages next to the
crate. The rusb transport is a cargo feature:

```
cargo test                      # 111 tests, hardware-free, no libusb needed
cargo test --features usb       # the same + compiles the rusb transport + the ioctl engines
cargo run --features usb --example list            # T2: discovery
cargo run --features usb --example bringup         # T3: read-only bring-up
cargo run --features usb --example probe_bootloader # T4: bootloader probe
cargo run --features usb --example session_full -- --cmos  # T5: full session
cargo run --features usb --example video -- --probe       # T6: V4L2 probe
cargo run --features usb --example video -- --cmos --frames 10  # T7: video
cargo run --features usb --example flash_mcu                   # T8 dry run
cargo run --features usb --example flash_mcu -- --confirm      # T8
cargo run --features usb --example records -- --cmos          # T12/T13: probe only / cold start
cargo run --features usb --example records -- --cmos --frames 10  # T14: full plane (FPGA + DSP + records)
cargo run --features usb --example records -- --cmos --fpga-only  # the FPGA download alone
```

`flash_mcu` reads `firmware/v2.6.0.6/app_m8051_2611.hex` by default
(`src/firmware.rs` finds the folder); `--hex <path-or-name>` selects
another copy of that file. The full ladder with PASS criteria and
failure collection: `docs/LINUX_TESTS.md` (turn 38/39, T8 updated turn
40).

## What exists today

- `src/protocol/runtime.rs` - the observed `7F 55` protocol: version,
  flash sequence (0101/blocks/0201/0301/0401, byte-exact from
  cap3+cap8), EEPROM reads with checksum verify (device ID, edition
  tag, calibration, codes), CMOS init (56-B + 24-B tables, 8-B
  chunks), polls, and the 0x0205 stream poll.
- `src/protocol/video.rs` - the UVC plane: 12-B payload headers,
  PTS-advance frame closure (`VideoAssembler`), two-channel 640-px
  raster split, probe/commit bodies, `StreamPollState`.
- `src/session.rs` - the lifecycle: probe phase ("2600" bootloader /
  "2619" runtime), connect (flash + re-enum hand-off signal, or
  session init), `recover()` (the self-reboot recovery - the sensor
  reboots itself every 31-157 s and the vendor engine re-flashes on
  every landing; so does the driver), `connect_readonly()` (NEW turn
  37 - the four EEPROM reads only, the P2.2 first-contact entry).
- `src/transport/reenum.rs` (NEW turn 37) - the re-enumeration
  decision core (`BusState`, `ReenumWaiter`, pure + unit-tested over
  the observed event shapes: gone -> runtime, bootloader relanding,
  timeout) and the rusb poll loop (`wait_runtime`).
- `src/transport/usb.rs` - rusb discovery + bulk I/O with the retry
  policy; `src/transport/udev.rs` - the udev rule for unprivileged
  access.
- `src/transport/v4l2.rs` - the PURE sysfs side of the video backend:
  /dev/video* node scan, the sensor cross-match (usb port chain <->
  video node interface dir) and fourcc formatting; unit-tested (the
  matcher rules, incl. the sibling-trap).
- `src/transport/v4l2_stream.rs` (NEW turn 44) - the V4L2 ioctl engine,
  PROMOTED from the example after the T7 bench PASS: the
  ABI-pinned UAPI mirror (every struct size/offset/ioctl number
  const-asserted) + `V4l2Dev` (QUERYCAP/G_FMT/S_FMT/REQBUFS/mmap/
  QBUF/DQBUF/STREAMON/STREAMOFF). The crate stays `deny(unsafe_code)`
  everywhere else; this module is the sanctioned raw-ABI exception.
- `src/transport/usbfs_iso.rs` (NEW turn 44) - the usbfs ISO engine,
  PROMOTED from the example after the T9 bench PASS: the
  ABI-pinned usbdevice_fs mirror + `IsoUrb` (one in-flight ISO URB)
  + control_out / control_in (turn 45: GET_CUR reads) /
  read_config_descriptor / disconnect_claim /
  set_interface / release_interface / wait_reap / discard_and_drain.
  `libc` is an optional regular dependency behind `usb` now (plain
  `cargo test` still builds neither engine).
- turn 45 additions: `--rate N` (rate-measurement mode - the ring
  never starved; sets the frame budget) + the measure-first loop
  discipline in both backends of `src/examples/video.rs`,
  `count_dropped_frames` in `src/protocol/video.rs` (the pure drop
  math, unit-tested), the packet-error classes
  (proto/overflow/ilseq) on the ISO summary line, and the
  GET_CUR(probe) dump after the ISO negotiation.
- `src/examples/session_full.rs` (turn 38) - the P2.4 test: full vendor
  session (EEPROM + CMOS register tables, writes gated behind
  `--cmos`) + one poll cycle + 0x0205 probes.
- `src/examples/video.rs` (turns 38-44) - the P2.5/P2.5b bench script
  on top of the promoted crate engines: `--probe` (read-only), the
  V4L2 stream run, the `--iso` raw run (`--alt N`, `--no-set-alt`),
  and `--recover` (turn 44, P2.4b): the self-reboot recovery loop -
  a gone device re-runs as a fresh attempt (session + backend rebuilt,
  frame counter / outdir / pooled stats carried over), the landing is
  re-flashed with the pinned image via the ungated `FLASH_CONFIRMED`
  path (budget 12 landings/run). PTS cadence reporting on the ISO
  path (`dt N.N fr` per frame + the deltas summary); pooled plane
  stats are sample-count-weighted now (the old pairwise mean
  understated channel A on mixed-size frames).
- `src/protocol/runtime.rs` - turn 38: `read_until_reply` fails FAST
  on a silent device (`REPLY_EMPTY_BUDGET`, 3 consecutive empty reads
  = ~3 s) instead of spinning 1024 x 1 s (~17 min).
- `src/calib.rs` - T24C16A EEPROM factory calibration parser
  (verified against your 24c16-dump.bin: |T| = 100 mm, R orthonormal)
  + `parse_calibration_record` for the live session read (turn 37)
  + `parse_calibration_payload` (turn 39) for the 120-B payload that
  `SessionInfo::calibration` actually holds - the first bench run fed
  it to the 121-B wire-record parser and printed "need 121, have 120".
- `src/examples/flash_mcu.rs` (NEW turn 39) - the P2.3 8051 firmware
  upload as a controlled hardware replay: dry run (both SHA-256 pins,
  no device touched) + `--confirm` run (waits out the 31-157 s
  bootloader window, the exact cap3 flash with full-image readback
  abort, key+launch, reenum wait, version + identity proof). Two-key
  gate: `FirmwareSet::verify_hex` + `mcu_image` pins AND the
  `FlashPermit` consent token (`FLASH_CONSENT_PHRASE`, unforgeable
  outside the crate). Since turn 40 the hex it sends ships with the
  crate.
- `src/firmware.rs` (NEW turn 40) - the `firmware/` folder and its
  lookup rules (`firmware_dir`, `resolve_hex`, `read_hex`, `load_set`):
  no `--hex` argument is the shipped `app_m8051_2611.hex`, a bare file
  name is looked up in the folder, anything else is a path. Pinned in
  `src/tests/firmware_files.rs` together with every shipped vendor file.
- `src/protocol/runtime.rs` (turn 39) - `FlashPermit` +
  `flash_mcu_permitted` + `FirmwareSet::verify_hex`; `flash_mcu`'s
  ungated path is open since the turn-41 double PASS
  (`FLASH_CONFIRMED` = true, flipped turn 42) - the consent-gated
  example stays the recommended interactive path.
- `src/protocol/ens.rs` (NEW turn 46) - the runtime record plane: the
  64-B OD type-0xF0 `StatusFrame`, the 640-B `WireRecord` (OD trailer
  @+0x27C, status byte @+0x25C + the f660 flag decode, blob stats for
  the bench), the 64-B PU type-7 `Type7Command` (zero ACK + payload
  builder), all constants with disassembly citations.
- `src/examples/records.rs` (NEW turn 46) - the T12 record-plane bench:
  session init (--cmos) -> the ENS probe (the vendor `0x10640`: 64 B
  from EP 0x83 x 10 @ 100 ms, expect type 0xF0) -> on success the
  handshake loop (announce -> 640-B record -> type-7 ACK) with raw
  dumps + per-record stats; VERDICT A/B printed with the exact next
  step.
- `src/{marker,records,handle,stream}.rs` - the xEye3Ddata record
  parser (x/y/z/quality offsets RESOLVED turn 46 - the values are
  host-computed by the vendor SVM; `nearest_marker` mirrors the
  vendor's smallest-z selection), marker model, handle events, reader
  thread.

## What is missing, in order

1. **The T15 bench rerun** (the parser bug is fixed, turn 53):
   `cargo run --features usb --example records -- --cmos --frames 10`.
   The idle bare-ack answer that killed the last run is now ACCEPTED
   and its raw bytes land in the outdir (the first bytes of that form
   anywhere - cap3/cap7 have none). Verdicts: records with code 04 =
   the Gen-2 marker plane is LIVE and the blob payload layout is the
   next decode; all code 00 / bare-ack = T16, the A/B with a video
   session running at the same time (the vendor's own live 0x0205
   records were all captured with an app consuming them).
2. **The blob payload layout** (after T15): the 64-B `0x0205`
   record beyond the frame counter - pair the raw dumps with the
   classifying.dll input model (the vendor classifier) and the
   StereoCameraBridge consumer; the marker x/y/z then either ride in
   the record or stay host-computed like the Gen-1 plane. The idle
   bare-ack form's flags/body (turn-53 dump) decodes in the same pass.
3. **P4 ROS 2: the rclrs glue** (`idong-ros2/src/lib.rs` +
   `node.rs`): declare the table-5 parameters, create the six
   interfaces with their QoS, run the executor loop that calls
   `NodeCore` (drain -> convert -> stamp -> publish), the
   `~/transition` service against the lifecycle machine, and the
   reader thread on the promoted backends (`transport::v4l2_stream`,
   `transport::usbfs_iso` are the node's video seam). The pure data
   layer is DONE (`src/ros/`, turn 48: params/lifecycle/pubsub/
   diagnostics/node, 24 unit tests); the glue is thin copy code but
   needs a ROS 2 install to compile against (rclrs + the generated
   idong_msgs crate exist only inside a colcon workspace).
4. **The usbCom PRE-LOOP** (Gen-1 only, turn 50 decode @0x114c0):
   wait for the stream, 2 ACKs, then PU 0x7FF -> OD 0x7EE ("Reset
   DSP", 6 tries) - needed only if a Gen-1 unit ever shows up.
5. **Channel-B decode** (optional): the run-11/13/14 benches
   confirmed channel B is NOT an image (flat, sd ~4; run 14: mean
   129.0 +- 4.3, row spread ~3, r(A,B) -0.37). The marker data on
   this unit flows as 0x0205 blob records (turn 51), so B is likely
   ISP sideband/telemetry; decoding it is a research nicety, not a
   driver blocker.

DONE on the turn-44 bench day (for the record): the P2.5 promotion
(#3 of the old list - both ioctl engines moved into the crate behind
the `usb` feature, `libc` an optional regular dependency), the P2.4b
auto-recovery (#4 - `video --recover` flashes and resumes on every
self-reboot landing, budget 12/run), and the T7 rerun that revised
the "uvcvideo cannot stream this firmware" verdict to
"state-dependent".

## Do we need more USB captures?

For the driver core: **no** - every layer is now byte-pinned, and the
one remaining unknown (the `ens_code.ldr` runtime-upload state machine
that the T12 verdict made relevant) was decoded statically from the
vendor DLL in turn 49 - the game capture the old plan asked for is
retired. One capture would still add value (optional): a capture of
the lobby actually passing the hardware test with the kit-37 patch
applied (validates the unlock end-to-end and shows the MC-calibration
exchange).

## Hardware notes for the bench day

- Linux sees the sensor as 0471:2600 (after power-up) or 0471:2500
  (runtime); MI_04 is the vendor interface (ep 0x02/0x82 bulk, 512-B
  maxpacket at runtime; the bootloader is 64-B maxpacket quirk).
- The bootloader maxpacket quirk (64 B at high speed) is accepted by
  rusb; transfers must be 64-B on 2600.
- The sensor self-reboots every 31-157 s (3x in cap7, 1x in cap8) -
  the session layer expects it; do not power-cycle manually. Every
  landing shows the bootloader 0471:2600 for a while - T8 can flash
  from any of them (the example waits the window out for you).
- The turn-39 bench note: right after a self-reboot the device can sit
  in the bootloader across replugs until something flashes it; on a
  pure-Linux bench that something is T8 (no vendor software needed).
- A `Resource busy` on opening MI_04 once after a re-enumeration was
  seen on the bench (addr 96) and cleared on rerun - the kernel was
  still settling the fresh composite device; rerun is the fix.
- NEVER write the T24C16A EEPROM (factory calibration) - the driver
  has no write path to it at all.
