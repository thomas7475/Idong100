//! P3 marker-record bench - T12/T13/T14/T15/T16 (turns 46/49/50/51/54).
//!
//! `cargo run --features usb --example records`
//! `cargo run --features usb --example records -- --cmos`
//! `cargo run --features usb --example records -- --cmos --frames 10`
//! `cargo run --features usb --example records -- --cmos --frames 10 --out recdir`
//! `cargo run --features usb --example records -- --cmos --frames 10 --video`
//!
//! What this does on the REAL sensor:
//!   1. enumerate - runtime device 0471:2500 must be present
//!   2. read-only identity (the four EEPROM reads, like bringup)
//!   3. WITH `--cmos` only: the vendor register phase - per CMOS sensor
//!      (index 2 then 3) a framed table phase (0x0004 START -> 0x0104
//!      56+24 B writes -> 0x0204 readbacks -> 0x0404 END), then the
//!      FPGA register table (0x0003 -> 0x0103 chunks -> 0x0203
//!      readbacks -> 0x0303) - exactly the wire sequence of cap7
//!      (t=53.0-55.7, three complete observations).
//!   4. PLATFORM CHECK (turn 51): the USB PID decodes the hardware
//!      generation the same way the vendor does (xeyezHal @0x16dd0).
//!      This unit (0471:2600/2500) is GENERATION 2 - the vendor's
//!      DownLoadFpga is a NO-OP there (the FPGA is configured from an
//!      on-board PROM), so the bitstream download is SKIPPED; `--fpga`
//!      forces it anyway (a Gen-1 unit needs it), `--fpga-only` runs
//!      just the download and stops.
//!   5. the BLOB PROBE (the Gen-2 record plane, turn 51):
//!      GET_CAL_INFO_START (`0x0005`, GetBlobBegin @0x8870) then a few
//!      64-B blob reads (`0x0205`, GetBlobData) - the vendor's data
//!      thread reads that command at USBComFPS = 35 while an app runs.
//!      `--ens` instead probes the GENERATION-1 record plane (EP 0x83,
//!      OD 0xF0 announce - the xEyeUSB usbCom worker @0x10640) and,
//!      when silent, the ens_code.ldr cold machine of turn 49.
//!   6. the verdict: records seen (ALIVE) or silence (the ladder below)
//!   7. the RECORD LOOP: `--frames N` blob reads at ~35 ms cadence,
//!      each decoded (frame counter + code byte) and dumped raw.
//!   8. T16 (`--video`): the A/B - the same blob reads once IDLE, then
//!      with a LIVE video session on uvcvideo's node, in ONE interleaved
//!      loop (poll `0x0205`, drain the ready video frames, sleep to the
//!      35-ms cadence - the vendor runs a data thread beside the video
//!      app; the device sees frames consumed and the blob poll in some
//!      order either way). Phase A dumps land as `blob-idle-*.bin`,
//!      phase B as `blob-video-*.bin`; `--device PATH` picks the node
//!      (default: the sysfs auto-match of the video example).
//!
//! Turn 53: the idle BARE-ACK form is accepted. The T15 bench hit
//! `protocol error: unexpected frame type 517 (expected 517)` - the
//! device answered an idle `0x0205` poll with a same-cmd frame whose
//! reply flag is CLEAR; the strict reader rejected its own expected
//! type and dropped the bytes. The reader now accepts any same-cmd
//! frame on the blob poll, decodes what is there, and the raw bytes
//! land in the outdir so the idle form's flags/body finally get seen
//! (cap3/cap7 have none of it - the vendor does not poll `0x0205`
//! while no app consumes).
//! Turn 54: the rerun landed the idle form's first bytes anywhere - 10/10
//! reads answered with a FULL 64-B record (not short), reply flag clear,
//! code `0x00`, every byte past the frame counter ZERO, and the LE-u32
//! field at body+2 advancing `+0x100 PER POLL` (0, 256, ..., 2304),
//! deterministic across two runs on two fresh landings. That field is
//! the VIDEO frame counter in the streaming form, so the idle form uses
//! it differently (poll counter? blob cursor? - the open decode); the
//! bench now prints the per-poll delta plus an all-zero-payload marker.
//!
//! The verdict ladder now: the plane ANSWERS at idle (the turn-54 idle
//! form above); T16 decides whether the records follow the video session
//! (fresh code-04 records under video) or stay idle even then - in that
//! case the blob payload gates (StereoCameraBridge / classifier state)
//! are the next decode.

#[cfg(feature = "usb")]
fn main() {
    use idong::protocol::Platform;

    println!("=== idong P3c record-plane bench (T15, turn 51) ===");
    println!();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmos = args.iter().any(|a| a == "--cmos");
    let frames = flag_value(&args, "--frames").parse::<usize>().unwrap_or(10);
    let outdir = {
        let v = flag_value(&args, "--out");
        if v.is_empty() {
            "records-out".to_string()
        } else {
            v
        }
    };
    let probe_only = args.iter().any(|a| a == "--probe-only");
    let no_fpga = args.iter().any(|a| a == "--no-fpga");
    let force_fpga = args.iter().any(|a| a == "--fpga");
    let fpga_only = args.iter().any(|a| a == "--fpga-only");
    let ens_plane = args.iter().any(|a| a == "--ens");
    let no_ldr = args.iter().any(|a| a == "--no-ldr");
    let no_match = args.iter().any(|a| a == "--no-match");
    let video = args.iter().any(|a| a == "--video");
    let device = flag_value(&args, "--device");

    println!("[1/7] enumerate");
    let devices = idong::list_devices();
    if devices.is_empty() {
        println!("      no sensor found - plug the sensor in (0471:2600/2500)");
        std::process::exit(1);
    }
    let mut platform: Option<Platform> = None;
    for d in &devices {
        println!("      bus {:3} addr {:3} {} {:?}", d.bus, d.address, d.vid_pid(), d.state);
        if platform.is_none() {
            platform = Platform::from_pid(d.pid);
        }
    }
    let runtime = devices.iter().any(|d| d.pid == idong::protocol::PID_RUNTIME);
    if !runtime {
        println!("      no runtime device 0471:2500 - flash it first (flash_mcu --confirm)");
        std::process::exit(1);
    }
    println!("      PASS: runtime device present");
    // The platform decode (turn 51): the same PID table the vendor's
    // xeyezHal auto-detect (@0x16dd0) uses - 0666/0668/2100 = Gen 1,
    // 2600/2500 = Gen 2.
    match platform {
        Some(p) => println!("      platform: {:?} (the vendor's 0x16dd0 PID decode)", p),
        None => println!("      platform: UNKNOWN PID - Gen-1 defaults apply"),
    }

    let mut t = match idong::UsbTransport::open_runtime() {
        Ok(t) => t,
        Err(e) => {
            println!("      FAIL: cannot open MI_04: {e}");
            println!("      - a 'Resource busy' right after a renum clears on rerun");
            std::process::exit(1);
        }
    };
    println!("      PASS: vendor interface MI_04 claimed (bulk pairs 0x02/0x82 + 0x03/0x83)");

    println!("[2/7] read-only identity");
    match idong::Session::connect_readonly(&mut t) {
        Ok(info) => {
            match idong::calib::parse_calibration_payload(&info.calibration) {
                Ok(cal) => println!(
                    "      device {} calibration |T| {:.1} mm fx {:.1} px",
                    info.device_id,
                    cal.baseline_mm(),
                    cal.mean_focal_px()
                ),
                Err(e) => println!("      device {} (calibration parse: {e})", info.device_id),
            }
            println!("      PASS: 7F 55 session layer answers (EEPROM reads)");
        }
        Err(e) => {
            println!("      FAIL: {e}");
            println!("      (the sensor self-reboots every 31-157 s - rerun on a fresh landing)");
            std::process::exit(1);
        }
    }

    if !cmos {
        println!("[3/7] session init SKIPPED (no --cmos)");
        println!("      The vendor register phase (both CMOS sensors + the FPGA");
        println!("      register table, framed 0x0004..0x0404 / 0x0003..0x0303) is");
        println!("      what arms the sensor - rerun with --cmos to send it.");
    } else {
        println!("[3/7] full session init (--cmos: the vendor register phase)");
        match idong::Session::connect(&mut t, idong::Phase::Runtime, &[], false) {
            Ok(mut session) => {
                if let Err(e) = session.poll_cycle() {
                    println!("      WARN: poll cycle: {e} (non-fatal for the probe)");
                } else {
                    println!(
                        "      PASS: register phase (2 sensors x 0x0004..0x0404 + FPGA 0x0003..0x0303)"
                    );
                    println!("            + poll cycle (6/6)");
                }
            }
            Err(e) => {
                println!("      WARN: {e} (continuing with the probe - read-only)");
            }
        }
    }

    // ---- [4/7]: the platform gate + the Gen-1 bitstream download ----
    let gen1 = platform == Some(Platform::Gen1);
    if ens_plane || gen1 {
        if !no_fpga {
            run_fpga_download(&mut t, fpga_only);
        } else {
            println!("[4/7] FPGA bitstream download SKIPPED (--no-fpga)");
        }
    } else if no_fpga {
        println!("[4/7] FPGA bitstream download SKIPPED (--no-fpga)");
    } else if force_fpga {
        println!("[4/7] --fpga: forcing the Gen-1 bitstream download on Gen-2 hardware");
        run_fpga_download(&mut t, fpga_only);
    } else {
        println!("[4/7] FPGA bring-up: SKIPPED - this is generation-2 hardware");
        println!("      (turn 51: the vendor's DownLoadFpga is a no-op returning success");
        println!("      on PID 2600/2500 - the FPGA is configured from an on-board PROM;");
        println!("      the wire proof: zero bitstream bytes across three complete vendor");
        println!("      connect cycles in cap7, and video streams with no download at all.");
        println!("      The T14 [4/7] silence was the 2619 firmware correctly ignoring a");
        println!("      Gen-1-only command. --fpga forces the download anyway.)");
    }

    if ens_plane {
        // ---- the GENERATION-1 record plane (kept for Gen-1 units) ----
        ens_plane_flow(&mut t, &args, probe_only, no_ldr, no_match, frames, outdir);
        return;
    }

    // ---- [5/7]: the GENERATION-2 blob probe ----
    println!();
    println!("[5/7] blob probe: GET_CAL_INFO_START (0x0005) + 64-B blob reads (0x0205)");
    println!("      (the Gen-2 record plane - xeyezHal GetBlobBegin @0x8870 /");
    println!("      GetBlobData, the command the vendor data thread polls at 35 Hz)");
    let mut session = idong::Session::wrap(&mut t);
    match session.blob_begin() {
        Ok(()) => println!("      PASS: 0x0005 GET_CAL_INFO_START answered"),
        Err(e) => {
            println!("      WARN: 0x0005: {e}");
            println!("      (the steady state re-sends it every ~10 s - a silent 0x0005");
            println!("      needs a fresh device landing; continuing with the reads)");
        }
    }

    if probe_only {
        println!();
        println!("PASS: probe-only run (--probe-only).");
        return;
    }

    // T16 (--video, turn 54): the A/B replaces the plain idle loop on
    // Linux; the plain [6/7] below stays byte-for-byte the T15 bench.
    if video && t16_video_or_notice(&mut session, frames, &outdir, &device) {
        return;
    }

    println!();
    println!("[6/7] blob reads: {} records @ ~35 ms (the USBComFPS cadence)", frames.max(5));
    let _ = std::fs::create_dir_all(&outdir);
    let tally = blob_poll_phase(&mut session, frames, &outdir, "blob", None);
    let records_seen = tally.answered;
    let nonempty = tally.fresh;

    println!();
    if records_seen == frames && nonempty > 0 {
        println!(
            "PASS: {records_seen}/{frames} blob records, {nonempty} with fresh frame data - raw dumps in {outdir}/."
        );
        println!("The marker plane is LIVE. The blob payload layout (the bytes");
        println!("beyond the frame counter) is the next decode target - pair the");
        println!("dumps with the classifying.dll input model.");
    } else if records_seen > 0 {
        println!(
            "PARTIAL: {records_seen}/{frames} blob records answered, {nonempty} with fresh data."
        );
        if nonempty == 0 {
            println!("Every reply carries code 0x00 or the idle bare-ack form (reply");
            println!("flag clear, turn 53): the record plane is ANSWERING but the");
            println!("device-side pipeline is not producing data. The vendor only");
            println!("polled 0x0205 itself while an app consumed the records (the");
            println!("ThirdLens capture; cap7's idle steady state has none at all)");
            println!("- T16 is the A/B with a video session running at the same time.");
        }
    } else {
        println!("FAIL: no blob record answered after GET_CAL_INFO_START.");
        println!("(corrected cap7 fact, turn 53: the vendor's idle steady state");
        println!("sends NO 0x0205 at all - 0x000d+0x040f pairs + 0x0005 only. The");
        println!("T16 A/B is the blob read with a video session running at the");
        println!("same time. The Gen-1 plane remains available with --ens.)");
    }
}

// ---- the blob-poll loop (T15 shape + the turn-54 delta/zero markers) ----

/// One phase's blob-read tally (used by the plain [6/7] verdict and the
/// T16 A/B comparison).
#[cfg(feature = "usb")]
struct PhaseTally {
    /// Polls answered (any same-cmd frame, lenient reader).
    answered: usize,
    /// Polls whose frame counter CHANGED and the code byte said NEW
    /// (0x04) - the "records are flowing" count.
    fresh: usize,
    /// Short records (the bare-ack form, < 40 B).
    bare: usize,
    /// Records whose every byte past the frame counter is zero (the
    /// turn-54 idle signature).
    zero_payload: usize,
    /// The distinct frame-counter deltas between consecutive answered
    /// polls (the T15 rerun showed +0x100 per poll at idle).
    deltas: std::collections::BTreeSet<u32>,
}

/// `polls` blob reads at ~35 ms cadence, each decoded (frame counter +
/// per-poll delta + code byte) and dumped raw as `<prefix>-NNN.bin`.
/// `between` runs after every poll - the T16 video phase drains the
/// ready video frames there, keeping ONE interleaved loop.
#[cfg(feature = "usb")]
fn blob_poll_phase(
    session: &mut idong::Session,
    polls: usize,
    outdir: &str,
    prefix: &str,
    mut between: Option<&mut dyn FnMut()>,
) -> PhaseTally {
    let mut tally = PhaseTally {
        answered: 0,
        fresh: 0,
        bare: 0,
        zero_payload: 0,
        deltas: std::collections::BTreeSet::new(),
    };
    let mut last_frame_no: Option<u32> = None;
    for i in 1..=polls {
        match session.poll_stream_raw() {
            Ok((state, record)) => {
                let fresh = last_frame_no.map(|p| state.frame_no != p).unwrap_or(true);
                let bare = record.len() < 34 + 6;
                // turn 54: the observed idle form is a FULL 64-B record
                // with every byte past the frame counter zero - name it.
                let zero_payload = record.len() > 12 && record[12..].iter().all(|&b| b == 0);
                let delta = match last_frame_no {
                    Some(p) => format!(" (+{})", state.frame_no.wrapping_sub(p)),
                    None => String::new(),
                };
                println!(
                    "      blob {i:3}: frame {:6}{} code 0x{:02X}{} aux {} ({} B{}){}",
                    state.frame_no,
                    delta,
                    state.code,
                    if state.new_frame { " (NEW)" } else { "" },
                    hex_head(&state.aux),
                    record.len(),
                    if bare { ", idle bare-ack form" } else { "" },
                    if zero_payload { ", payload all-zero" } else { "" },
                );
                if i <= 3 || state.new_frame {
                    println!("            {}", hex_head(&record[..record.len().min(32)]));
                }
                let _ = std::fs::write(
                    std::path::Path::new(&outdir).join(format!("{prefix}-{i:03}.bin")),
                    &record,
                );
                if fresh && state.new_frame {
                    tally.fresh += 1;
                }
                if bare {
                    tally.bare += 1;
                }
                if zero_payload {
                    tally.zero_payload += 1;
                }
                if let Some(p) = last_frame_no {
                    tally.deltas.insert(state.frame_no.wrapping_sub(p));
                }
                last_frame_no = Some(state.frame_no);
                tally.answered += 1;
            }
            Err(e) => {
                println!("      blob {i}: {e}");
                break;
            }
        }
        if let Some(b) = &mut between {
            b();
        }
        std::thread::sleep(std::time::Duration::from_millis(35));
    }
    tally
}

// ---- T16: the A/B with a live video session (turn 54) ----

/// The T16 dispatcher: on Linux this runs the real A/B (`--video`) and
/// returns true; elsewhere it explains why not and returns false so the
/// plain idle reads follow.
#[cfg(all(feature = "usb", target_os = "linux"))]
fn t16_video_or_notice(
    session: &mut idong::Session,
    frames: usize,
    outdir: &str,
    device: &str,
) -> bool {
    t16_ab(session, frames, outdir, (!device.is_empty()).then_some(device));
    true
}

#[cfg(not(all(feature = "usb", target_os = "linux")))]
fn t16_video_or_notice(
    _session: &mut idong::Session,
    _frames: usize,
    _outdir: &str,
    _device: &str,
) -> bool {
    println!("[6/7] --video: the T16 A/B needs Linux (uvcvideo) - the idle reads follow");
    false
}

/// The T16 A/B (turn 54): phase A = idle blob reads (the turn-54 idle
/// form expected), phase B = the SAME reads with a live video session -
/// one interleaved loop, the video frames drained between the polls.
/// The verdict names the branch: records follow the video session, or
/// the pipeline stays idle even under load (the blob payload gates are
/// the next decode), or the plane goes silent mid-video.
#[cfg(all(feature = "usb", target_os = "linux"))]
fn t16_ab(session: &mut idong::Session, polls: usize, outdir: &str, device: Option<&str>) {
    use std::time::{Duration, Instant};

    use t16_video::VideoCompanion;

    let polls = polls.max(1);
    println!();
    println!("[6/7] T16 A/B: {polls} idle blob reads, then {polls} under a live video session");
    println!("      (the turn-54 idle form: 64 B, reply flag clear, code 0x00, the LE-u32");
    println!("      field +0x100 per poll; the vendor's data thread polls this plane at");
    println!("      35 Hz while the app consumes the video frames)");

    println!("      phase A - idle (the baseline, blob-idle-*.bin)");
    let idle = blob_poll_phase(session, polls, outdir, "blob-idle", None);

    println!();
    println!("      phase B - the video session (blob-video-*.bin)");
    let mut vid = match VideoCompanion::start(device) {
        Ok(v) => v,
        Err(e) => {
            println!("      FAIL: video setup: {e}");
            println!("      (the A/B needs live video; phase A above is the idle baseline)");
            std::process::exit(2);
        }
    };
    // the video must be LIVE before phase B counts as "under video"
    let t0 = Instant::now();
    loop {
        if let Err(e) = vid.drain(200) {
            println!("      FAIL: DQBUF: {e} - no A/B without the stream");
            vid.stop();
            std::process::exit(2);
        }
        if vid.frames >= 3 || t0.elapsed() > Duration::from_secs(3) {
            break;
        }
    }
    if vid.frames == 0 {
        println!("      FAIL: STREAMON ok but no video frame within 3 s (dmesg | tail -50)");
        vid.stop();
        std::process::exit(2);
    }
    println!(
        "      video is live: {} frame(s) in {:.1} s - the A/B reads start",
        vid.frames,
        t0.elapsed().as_secs_f32()
    );

    let vid_before = vid.frames;
    let video = {
        let mut between = || {
            let _ = vid.drain(0);
        };
        blob_poll_phase(session, polls, outdir, "blob-video", Some(&mut between))
    };
    let consumed = vid.frames - vid_before;
    vid.stop();

    println!();
    println!(
        "[7/7] T16 verdict (the A/B, {polls} reads per phase, {consumed} video frames consumed)"
    );
    println!(
        "      idle : {}/{} answered ({} bare, {} all-zero), {} fresh (code 04), deltas {:?}",
        idle.answered, polls, idle.bare, idle.zero_payload, idle.fresh, idle.deltas
    );
    println!(
        "      video: {}/{} answered ({} bare, {} all-zero), {} fresh, deltas {:?}",
        video.answered, polls, video.bare, video.zero_payload, video.fresh, video.deltas
    );

    if video.fresh > 0 && idle.fresh == 0 {
        println!();
        println!("PASS: the record plane is frame-coupled to the video session - fresh blob");
        println!("records only while video frames are consumed. The blob payload layout");
        println!("(the bytes beyond the frame counter) is the next decode target - pair");
        println!("the blob-video-*.bin dumps with the classifying.dll input model.");
    } else if video.answered == polls && video.fresh == 0 {
        println!();
        println!("PARTIAL: the plane answers under video but the pipeline still produces");
        println!("no records. The vendor only saw records while an app CONSUMED them (the");
        println!("ThirdLens capture: 2,963 exchanges under load, zero idle), so the gate");
        println!("is device-side: the blob payload gates (StereoCameraBridge / the");
        println!("classifier state behind GetADataFromUSB) are the next decode.");
        if !video.deltas.is_empty() && video.deltas != idle.deltas {
            println!();
            println!(
                "      NOTE: the reply form changed under video - frame_no deltas {:?}",
                idle.deltas
            );
            println!("      idle -> {:?} video - the counter switched forms.", video.deltas);
        }
    } else if video.answered == 0 {
        println!();
        println!("PARTIAL: 0x0205 went silent under the video session (0/{polls} answered).");
        println!("      That matches the turn-42..47 in-stream polls (never completed");
        println!("      mid-stream) - rerun once on a fresh landing to tell a mid-A/B");
        println!("      self-reboot from a real gate.");
    } else {
        println!();
        println!(
            "PARTIAL: {}/{} answered under video - a mid-phase form change or a",
            video.answered, polls
        );
        println!(
            "      self-reboot; send the output (the blob-video-*.bin dumps carry the bytes)."
        );
    }
}

#[cfg(all(feature = "usb", target_os = "linux"))]
mod t16_video {
    //! The T16 video companion: open uvcvideo's node, negotiate the
    //! 640x480 format, STREAMON, and CONSUME frames (DQBUF + immediate
    //! QBUF) on the CALLER's thread - the records bench interleaves the
    //! blob polls with the frame drains in ONE loop (the vendor runs a
    //! 35-Hz data thread beside the video app; the device only sees
    //! frames being consumed and the blob poll, in whatever order).

    use std::io;
    use std::path::PathBuf;

    use idong::protocol::{PID_RUNTIME, VID};
    use idong::transport::v4l2::{fourcc_str, sensor_nodes, sensor_usb_ports, video_nodes};
    use idong::transport::v4l2_stream::{uapi, V4l2Dev};

    /// The video side of the A/B (uvcvideo's node, mmap streaming) -
    /// the setup report is printed by [`Self::start`]; the bench only
    /// needs the frame count afterwards.
    pub struct VideoCompanion {
        dev: V4l2Dev,
        /// Frames consumed since start (DQBUF arrivals).
        pub frames: u32,
    }

    fn cstr(b: &[u8]) -> String {
        String::from_utf8_lossy(b).trim_end_matches('\0').to_string()
    }

    /// The auto-match of the video example: /dev/video* nodes tied to
    /// the 0471:2500 runtime, then the one that can actually capture.
    fn pick_node(device: Option<&str>) -> Result<PathBuf, String> {
        if let Some(d) = device {
            return Ok(PathBuf::from(d));
        }
        let nodes = video_nodes();
        if nodes.is_empty() {
            return Err("no /dev/video* nodes at all (uvcvideo did not bind)".into());
        }
        let ports = sensor_usb_ports(VID, PID_RUNTIME);
        let hits = sensor_nodes(&nodes, &ports);
        match hits.len() {
            1 => Ok(hits[0].dev.clone()),
            0 => Err(
                "no /dev/video* node matched the sensor (self-reboot landing? rerun on a fresh runtime)"
                    .into(),
            ),
            _ => {
                for n in &hits {
                    if let Ok(d) = V4l2Dev::open(&n.dev) {
                        if d.is_capture() {
                            return Ok(n.dev.clone());
                        }
                    }
                }
                Err("several nodes matched but none can capture - pass --device /dev/videoN".into())
            }
        }
    }

    impl VideoCompanion {
        /// Open, negotiate 640x480 (the vendor commit), REQBUFS 4 +
        /// mmap + queue, STREAMON. `Err` = the A/B cannot run (the
        /// message says why).
        pub fn start(device: Option<&str>) -> Result<VideoCompanion, String> {
            let node = pick_node(device)?;
            let mut dev =
                V4l2Dev::open(&node).map_err(|e| format!("open {}: {e}", node.display()))?;
            let c = dev.caps();
            let driver = cstr(&c.driver);
            if !dev.is_capture() {
                return Err(format!("{} (driver {driver}) is not a capture node", node.display()));
            }
            if dev.device_caps() & uapi::CAP_STREAMING == 0 {
                return Err("the node has no mmap streaming I/O".into());
            }
            let mut pix = dev.get_format().map_err(|e| format!("G_FMT: {e}"))?;
            if pix.width != 640 || pix.height != 480 {
                pix.width = 640;
                pix.height = 480;
                pix = dev.set_format(pix).map_err(|e| format!("S_FMT: {e}"))?;
            }
            let fmt = format!(
                "{}x{} {} bpl {} size {}",
                pix.width,
                pix.height,
                fourcc_str(pix.pixelformat),
                pix.bytesperline,
                pix.sizeimage
            );
            let nbufs = dev
                .request_buffers(4)
                .map_err(|e| format!("REQBUFS: {e} (another process streaming from the node?)"))?;
            for i in 0..nbufs {
                dev.map_buffer(i).map_err(|e| format!("mmap buffer {i}: {e}"))?;
                dev.queue(i).map_err(|e| format!("QBUF {i}: {e}"))?;
            }
            dev.stream_on().map_err(|e| {
                format!("STREAMON: {e} (dmesg | tail -50 tells the alt-setting story)")
            })?;
            println!("      video node {} (driver {}, {})", node.display(), driver, fmt);
            println!(
                "      PASS: STREAMON ({} mmap buffers) - frames flow while the A/B polls",
                nbufs
            );
            Ok(VideoCompanion { dev, frames: 0 })
        }

        /// Consume whatever is ready: DQBUF + immediate QBUF, every
        /// arrival counted (`timeout_ms` 0 = the between-polls drain,
        /// bounded so a flood cannot pin the loop).
        pub fn drain(&mut self, timeout_ms: i32) -> io::Result<u32> {
            let mut got = 0u32;
            while got < 8 {
                match self.dev.dq(timeout_ms)? {
                    Some((idx, _bytesused, _seq, _ts)) => {
                        self.dev.queue(idx)?;
                        self.frames += 1;
                        got += 1;
                    }
                    None => break,
                }
            }
            Ok(got)
        }

        /// STREAMOFF (the V4l2Dev drop finishes the teardown).
        pub fn stop(mut self) {
            self.dev.stream_off();
        }
    }
}

#[cfg(feature = "usb")]
fn run_fpga_download(t: &mut idong::UsbTransport, fpga_only: bool) {
    println!("[4/7] FPGA bring-up: download A_a_v4.4_BG0313.bit (Gen-1 StartFlow step 3)");
    let set = match idong::firmware::load_set() {
        Ok(s) => s,
        Err(e) => {
            println!("      FAIL: firmware set: {e}");
            std::process::exit(2);
        }
    };
    println!(
        "      bitstream {} B (XC3S400A work_top.ncd) - bit-reversed, {} chunks of 64 KiB",
        set.bit.len(),
        set.bit.len().div_ceil(idong::protocol::fpga::FPGA_CHUNK)
    );
    let mut dl = idong::protocol::fpga::FpgaDownload::new(t);
    match dl.run(&set.bit) {
        Ok(rep) => {
            for m in &dl.milestones {
                println!("      milestone: {m}");
            }
            println!("      QUERY_CFG reply: {}", hex_head(&rep.query_reply));
            println!(
                "      PASS: the FPGA is configured ({} B in {} chunks)",
                rep.size, rep.chunks
            );
        }
        Err(e) => {
            println!("      FAIL: {e}");
            println!("      (on Gen-1 hardware this is the fatal case - check the flash");
            println!("      state and rerun; on Gen-2 hardware the firmware correctly");
            println!("      ignores the command - that is the T14 result, not a bug)");
            std::process::exit(2);
        }
    }
    if fpga_only {
        println!();
        println!("PASS: fpga-only run (--fpga-only).");
        return;
    }
}

#[cfg(feature = "usb")]
fn ens_plane_flow(
    t: &mut idong::UsbTransport,
    args: &[String],
    probe_only: bool,
    no_ldr: bool,
    no_match: bool,
    frames: usize,
    outdir: String,
) {
    use idong::protocol::ens::{ColdStart, HotStart};
    use idong::protocol::{ENS_PROBE_TIMEOUT, ENS_PROBE_TRIES, EP_RECORD_IN, RECORD_FRAME_LEN};

    // kept: the GENERATION-1 record plane (EP 0x83/0x03, PU/OD framing)
    println!();
    println!(
        "[5/7-ens] Gen-1 ENS probe: EP 0x83, 64 B x {ENS_PROBE_TRIES} @ 100 ms, expecting OD 0xF0"
    );
    let no_ldr = no_ldr || args.iter().any(|a| a == "--no-ldr");
    let mut probe_saw = None;
    for try_no in 1..=ENS_PROBE_TRIES {
        match t.read_bulk_ep(EP_RECORD_IN, RECORD_FRAME_LEN, ENS_PROBE_TIMEOUT) {
            Ok(buf) if buf.len() == RECORD_FRAME_LEN => {
                match idong::protocol::ens::StatusFrame::parse(&buf) {
                    Some(f) => {
                        println!(
                            "      frame after {try_no} tries: OD type 0x{:04X} (payload head: {})",
                            f.frame_type(),
                            hex_head(&f.bytes[6..16])
                        );
                        probe_saw = Some(f);
                        break;
                    }
                    None => {
                        println!(
                            "      try {try_no}: 64 B arrived but not a type-0xF0 OD frame: {}",
                            hex_head(&buf[..16])
                        );
                    }
                }
            }
            Ok(buf) if buf.is_empty() => { /* timeout - quiet, the probe budget runs */ }
            Ok(buf) => println!("      try {try_no}: short read {} B (expected 64)", buf.len()),
            Err(e) => println!("      try {try_no}: read error: {e}"),
        }
    }

    let Some(_first) = probe_saw else {
        println!();
        println!("      VERDICT B: no type-0xF0 record stream on EP 0x83.");
        println!("      (turn 51: on Gen-2 hardware this is EXPECTED - that plane is");
        println!("      Gen-1-only; the records flow as 0x0205 blob reads instead.)");
        if no_ldr || probe_only {
            println!("      --no-ldr/--probe-only: upload refused.");
            println!("FAIL: probe exhausted (--no-ldr)");
            std::process::exit(2);
        }
        println!();
        println!("[6/7-ens] cold start: the 8-state ens_code.ldr upload (sha256-pinned)");
        let set = match idong::firmware::load_set() {
            Ok(s) => s,
            Err(e) => {
                println!("      FAIL: firmware set: {e}");
                std::process::exit(2);
            }
        };
        println!(
            "      loader image: {} B (crc32_ens 0x{:08X}, {} chunks of 64)",
            set.ldr.len(),
            idong::protocol::ens::crc32_ens(&set.ldr),
            set.ldr.len().div_ceil(64)
        );
        let mut cs = ColdStart::new(t, &set.ldr);
        match cs.run(!no_match) {
            Ok(out) => {
                for m in &cs.milestones {
                    println!("      milestone: {m}");
                }
                println!(
                    "      DSP version {} device ID {}",
                    String::from_utf8_lossy(&out.dsp_version),
                    String::from_utf8_lossy(&out.device_id)
                );
                println!("      PASS: the cold start completed (the DSP runs)");
            }
            Err(e) => {
                println!("      FAIL: {e}");
                std::process::exit(2);
            }
        }
        startup_done(t, frames, outdir, true);
        return;
    };

    println!("      PASS: the Gen-1 record plane is ALIVE (type-0xF0 frames flow)");
    if probe_only {
        println!();
        println!("PASS: probe-only run (--probe-only).");
        return;
    }
    println!();
    println!("[6/7-ens] hot start: 3 record cycles + lens/DID exchange (0x10640 + 0x10900)");
    let mut hs = HotStart::new(t);
    match hs.run() {
        Ok(Some(out)) => {
            for m in &hs.milestones {
                println!("      milestone: {m}");
            }
            println!(
                "      DSP version {} device ID {}",
                String::from_utf8_lossy(&out.dsp_version),
                String::from_utf8_lossy(&out.device_id)
            );
            println!("      PASS: the hot start completed");
        }
        Ok(None) => {
            println!("      FAIL: the stream vanished mid-probe - rerun");
            std::process::exit(2);
        }
        Err(e) => {
            println!("      FAIL: {e}");
            std::process::exit(2);
        }
    }
    startup_done(t, frames, outdir, false);
}

#[cfg(feature = "usb")]
fn startup_done(t: &mut idong::UsbTransport, frames: usize, outdir: String, cold: bool) {
    use std::time::Duration;

    use idong::protocol::{EP_RECORD_IN, EP_RECORD_OUT, RECORD_FRAME_LEN, RECORD_WIRE_LEN};

    let how = if cold { "cold start" } else { "hot start" };
    println!();
    println!(
        "[7/7-ens] handshake loop after {how}: {frames} records (status -> 640-B record -> type-7 ACK)"
    );
    let _ = std::fs::create_dir_all(&outdir);
    let mut ack = idong::protocol::ens::Type7Command::ack_zeros();
    let mut ok = 0usize;
    for i in 1..=frames {
        let status = match t.read_bulk_ep(EP_RECORD_IN, RECORD_FRAME_LEN, Duration::from_secs(2)) {
            Ok(buf) if buf.len() == RECORD_FRAME_LEN => buf,
            Ok(buf) if buf.is_empty() => {
                println!("      record {i}: no announcement within 2 s - stream stopped");
                break;
            }
            Ok(buf) => {
                println!("      record {i}: short announcement ({} B) - stop", buf.len());
                break;
            }
            Err(e) => {
                println!("      record {i}: announcement read error: {e} - stop");
                break;
            }
        };
        let status = match idong::protocol::ens::StatusFrame::parse(&status) {
            Some(f) => f,
            None => {
                println!("      record {i}: announcement is not OD type 0xF0 - stop");
                break;
            }
        };
        let wire = match t.read_bulk_ep(EP_RECORD_IN, RECORD_WIRE_LEN, Duration::from_secs(2)) {
            Ok(buf) if buf.len() == RECORD_WIRE_LEN => buf,
            Ok(buf) => {
                println!("      record {i}: record read {} B (expected 640) - stop", buf.len());
                break;
            }
            Err(e) => {
                println!("      record {i}: record read error: {e} - stop");
                break;
            }
        };
        let record = match idong::protocol::ens::WireRecord::parse(&wire) {
            Some(r) => r,
            None => {
                println!("      record {i}: OD trailer magic missing - stop");
                break;
            }
        };
        if let Err(e) = t.write_bulk_ep(EP_RECORD_OUT, &ack.bytes, Duration::from_secs(1)) {
            println!("      record {i}: ACK write failed: {e} - stop");
            break;
        }
        let s = record.status();
        println!(
            "      record {i:3}: announce {} | blob {nn:4} nonzero B | status 0x{raw:02X} (mode {m}, flags {fa}{fb}{fc})",
            hex_head(&status.bytes[6..16]),
            raw = s.raw,
            m = s.mode,
            nn = record.blob_nonzero(),
            fa = if s.flag_a { 'A' } else { '-' },
            fb = if s.flag_b { 'B' } else { '-' },
            fc = if s.flag_c { 'C' } else { '-' },
        );
        let _ = std::fs::write(
            std::path::Path::new(&outdir).join(format!("record-{i:03}.bin")),
            &record.bytes,
        );
        ack = idong::protocol::ens::Type7Command::ack_zeros();
        ok += 1;
    }

    println!();
    if ok == frames {
        println!("PASS: {ok}/{frames} records exchanged after the {how}, raw dumps in {outdir}/.");
    } else if ok > 0 {
        println!("PARTIAL: {ok}/{frames} records, then the stream stopped.");
    } else {
        println!("FAIL: no complete record exchanged after the {how}.");
    }
}

#[cfg(feature = "usb")]
fn flag_value(args: &[String], flag: &str) -> String {
    args.iter().position(|a| a == flag).and_then(|p| args.get(p + 1)).cloned().unwrap_or_default()
}

#[cfg(feature = "usb")]
fn hex_head(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(" ")
}

#[cfg(not(feature = "usb"))]
fn main() {
    println!("this example needs the usb feature: cargo run --features usb --example records");
}
