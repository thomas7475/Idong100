# Chat context backup - turn 53 - 2026-11-29

Project: idong100 (Toltech / i-dong "idong Sensor V2.6.0.6", USB 0471:2600
boot -> 0471:2500 running). Repo:
https://github.com/thomas7475/Idong100.git (main 847213f = the turn-53
state: the T15 parser fix a695192 + the backups commit; both PUSHED
and verified). The T15-rerun bench command is at the bottom.

## User message of turn 53

The user's two bench runs pasted: (1) flash_mcu --confirm PASS again
(the third controlled replay: hex pins PASS, consent PASS, bootloader
0471:2600 bus 1 addr 13 version "2600", 335 blocks + readback matched
21,411 B, key + launch accepted, re-enum 0471:2500 addr 14 version
"2619", device ID AB460DC8BA12C6840B49CD5786C329DD, edition 000T,
code B 2613, calibration |T| 100.0 mm fx 432.3 px); (2) the T15
records bench: steps [1/7]-[5/7] PASS (enumerate, identity, the full
vendor register phase + poll cycle 6/6, the Gen-2 platform gate
skipping the bitstream, 0x0005 GET_CAL_INFO_START answered), [6/7]
FAIL on blob 1: `protocol error: unexpected frame type 517 (expected
517)`. Ask: "resolve this issue, push the backups and context backup
to git as well".

## What turn 53 found - the headline

**THE T15 FAIL WAS A PARSER BUG, AND THE FAILURE IS THE FIRST LIVE
SIGHTING OF THE IDLE 0x0205 ANSWER FORM.**

1. THE SELF-CONTRADICTION: `read_until_reply` accepted only
   `f.reply && f.cmd == cmd`; a same-cmd frame with the reply flag
   CLEAR fell into the error arm printing kind == expected. The
   device DID answer the idle blob poll (0x0205 = 517) - the reader
   refused its own expected type and dropped the bytes, so the bench
   counted zero records.
2. THE CAP7 CORRECTION (a turn-51 claim dies): the cap7 histogram has
   ZERO 0x0205 exchanges - out 000d -> in 000d x7, out 040f x2, out
   0005 x8. The idle steady state is 0x000d+0x040f pairs ~1.4 s +
   0x0005 every ~10 s. The vendor NEVER polls the blob read without
   an app consuming (the ThirdLens capture's 2,963 exchanges were all
   under load). So the bare-ack form (a 0x0205 answer with the reply
   flag clear) is in NO capture - our own idle poll produced its
   first live sighting, and the strict reader threw it away. The
   exact flags/body of the idle answer stay unknown until the rerun
   dumps them.
3. THE FIX (commit a695192):
   - read_until_reply split into read_reply_inner(cmd, accept_bare);
     the blob path (poll_stream/poll_stream_raw) uses
     read_until_reply_lenient and accepts ANY same-cmd frame -
     rep.encode() round-trips the flags byte, so the idle answer
     lands byte-exact in the bench outdir;
   - StreamPollState gained the REAL code byte (body[1]; the bench
     printed aux[0] as "code" before - body[1] is the vendor code:
     04 = a new frame is ready) + parse_lenient (short/unknown
     bodies decode what is there; the full 34-B record form parses
     exactly as before);
   - every OTHER command keeps the strict rule but names the shape
     precisely: ProtocolError::BareAck { cmd, flags, body_len }; the
     old BadType stays for genuinely foreign cmds (kind != expected
     by definition now);
   - the records bench prints the record length + an "idle bare-ack
     form" marker; its FAIL text no longer cites the wrong cap7
     claim.
4. TESTS +4 = 174 green in BOTH feature states (from 170): the
   bare-ack accept (the T15 shape 7f 55 05 02 00 00 00 00 -> Ok,
   record byte-exact), the unknown-flags keeper (flags 0x02 + a 3-B
   body kept verbatim, code = body[1]), the strict reader naming
   BareAck{cmd 0x000d, flags 0, body_len 2}, the wrong-cmd BadType
   guard (0x040f vs 0x000d). Nightly fmt clean, examples
   warning-free both states.
5. THE BACKUPS IN THE REPO (commit 847213f): backups/ now carries
   every archived chat context backup (2026-11-18 .. turn 52) + the
   turn-52 push record + an indexing README. From turn 53 on each
   turn's backup md is committed to the repo too; the download zips
   keep the binary artifacts, the md files are the durable copy.
6. BOTH COMMITS PUSHED via the PAT path (inline in the push URL only,
   masked everywhere): 5254432..847213f main -> main; verified from
   the read side (list_commits: a695192 + 847213f with full
   messages).

## NEXT BENCH (T15 rerun, then T16) - on the machine with the sensor

```
cargo run --features usb --example records -- --cmos --frames 10
```
- The idle bare-ack answer that killed the last run is now ACCEPTED:
  blob lines print `code 0x.. (N B, idle bare-ack form)` and the raw
  bytes land in records-out/blob-XXX.bin - send those bytes back;
  they are the first capture of that form anywhere.
- records with code 04 (NEW) = the Gen-2 marker plane is LIVE; the
  blob payload layout (bytes past the frame counter) is the next
  decode, paired with the classifying.dll input model.
- all code 00 / bare-ack = T16: the A/B with a video session running
  at the same time (the vendor only SAW live records while consuming
  them): run the video example and the records bench in parallel, or
  extend the records bench to open the V4L2 stream between [5/7] and
  [6/7] (--with-video flag is the natural place).

## Standing rules

English only; zips + chat backup in download/ every turn AND the
backup md committed to the repo (from turn 53); PAT never printed or
stored (inline in the one push command per turn); pure cmd .bat, no
PowerShell; never full cargo builds (use -j 2).

## Open threads

- T15 rerun with the idle dump (the command above) - send the
  blob-XXX.bin bytes.
- The 0x0205 blob payload layout decode + the idle bare-ack flags/
  body (needs the T15 rerun dumps).
- T16: the A/B with a video session running.
- P4 ROS 2 rclrs glue: still pending a ROS 2 install.
