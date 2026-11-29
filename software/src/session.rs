//! Session lifecycle - the full observed vendor flow as one state machine.
//!
//! Wire-confirmed in captures cap2/cap3/cap4 (sessions) and cap8 (the
//! full boot cycle, turn 35): after power-up the sensor sits in its
//! 8051 bootloader (USB 0471:2600, version string "2600"); the host
//! flashes `app_m8051_2611.hex` (the [`runtime::RuntimeSession`]
//! flash sequence - begin, 64-B raw blocks, verify + echo readback,
//! key, launch), the device re-enumerates as the runtime composite
//! (0471:2500, version "2619") and the session init runs: EEPROM
//! reads (edition tag, code B, factory calibration, device ID),
//! the CMOS register tables, then the steady-state poll cycle.
//!
//! # Self-reboot recovery (cap8, turn 35)
//!
//! The sensor drops back to the bootloader state by itself every
//! 31-157 s (observed three times in cap7, once in cap8 at t=17.8 s).
//! The vendor engine never tries to boot the resident image - it
//! re-runs the COMPLETE flash sequence on every bootloader landing
//! and then resumes the session. [`Session::recover`] models exactly
//! that: a probe that answers "2600" (or errors like a vanished
//! device) means re-flash, wait for the re-enumeration, reconnect.
//!
//! # Who owns what
//!
//! This module is pure orchestration over [`Transport`]; the
//! re-enumeration itself (watching USB, reopening the new device,
//! claiming MI_04) is a transport-layer job (`transport::reenum`):
//! [`IdongError::NeedsReenumeration`] is the hand-off signal.

use crate::error::{IdongError, Result};
use crate::protocol::runtime::{RuntimeSession, IMAGE_SIZE};
use crate::protocol::video::StreamPollState;
use crate::transport::Transport;

/// Bootloader version string (0471:2600, MCU image not loaded).
pub const VERSION_BOOTLOADER: &str = "2600";
/// Runtime version string (0471:2500, session-capable).
pub const VERSION_RUNTIME: &str = "2619";

/// The observed steady-state command rotation (cap2/3/4): these
/// commands rotate roughly every 7-10 s while no stream runs. Turn 51
/// decoded what they actually are - not generic polls but the bare
/// fragments of the vendor's register-phase commands, re-sent by the
/// engine's recovery loop: 0x0003 = FPGA_CFG_START, 0x0004 =
/// CMOS_CFG_START, 0x0005 = GET_CAL_INFO_START, 0x000D = the
/// device-state query, 0x0404 = CMOS_CFG_END, 0x040F = the LED-family
/// command. The device answers any of them at any time.
pub const POLL_CYCLE: [u16; 6] = [0x0003, 0x0004, 0x0005, 0x000D, 0x0404, 0x040F];

/// Where the transport layer should take over again:
/// [`IdongError::NeedsReenumeration`] is returned after a successful
/// launch (see [`Session::connect`]).

/// The device phase as one `0x0008` version probe reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Phase {
    /// Bootloader (0471:2600) - flash required.
    Bootloader,
    /// Runtime (0471:2500) - session possible.
    Runtime,
}

/// Everything the vendor session init collects (cap2/3/4 + the
/// engine gates of turn 33/34).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SessionInfo {
    /// The 32-char device ID from EEPROM 0x0300 (e.g.
    /// "AB460DC8BA12C6840B49CD5786C329DD" on the captured unit).
    pub device_id: String,
    /// Edition tag from EEPROM 0x0322 ("000T" on the captured unit).
    pub code_a: String,
    /// Version code from EEPROM 0x0328 ("2613").
    pub code_b: String,
    /// Factory calibration payload (120 B) - parse with
    /// [`crate::calib::parse_calibration_payload`] (the runtime layer
    /// already verified the wire checksum; a 121-B wire record would
    /// need [`crate::calib::parse_calibration_record`] instead - the
    /// turn-39 bring-up fix).
    pub calibration: Vec<u8>,
    /// How many bootloader landings this session already recovered
    /// from (each one re-flashed the MCU, exactly like the engine).
    pub recoveries: u32,
}

/// The lifecycle manager. One instance, one transport, one phase.
pub struct Session<'a> {
    inner: RuntimeSession<'a>,
    phase: Phase,
    info: SessionInfo,
}

impl<'a> Session<'a> {
    /// Probe the phase: one `0x0008` version read.
    ///
    /// "2600" (or a transport error on an already-vanished device -
    /// the caller retries until the bootloader shows up) = bootloader.
    pub fn probe(transport: &mut dyn Transport) -> Result<Phase> {
        let mut inner = RuntimeSession::new(&mut *transport);
        match inner.get_version() {
            Ok(v) if v == VERSION_RUNTIME => Ok(Phase::Runtime),
            Ok(v) if v == VERSION_BOOTLOADER => Ok(Phase::Bootloader),
            Ok(v) => Err(IdongError::Usb(format!("unknown sensor version {v:?}"))),
            // A read error while probing is a "device gone" signal:
            // the caller maps it to a re-enumeration wait, not a hard
            // failure (the self-reboot makes this a normal event).
            Err(e) => Err(e),
        }
    }

    /// Connect a session on a transport whose phase is known, or
    /// recover a self-rebooted device.
    ///
    /// * [`Phase::Bootloader`] - flash `image` (the exact observed
    ///   sequence, gated by `FLASH_CONFIRMED` + `write_risk`), then
    ///   return [`IdongError::NeedsReenumeration`]: drop the
    ///   transport, open the 0471:2500 device, call `connect` again.
    /// * [`Phase::Runtime`] - the observed session init: EEPROM reads
    ///   (device ID, edition tag, code B, calibration) + the CMOS
    ///   register tables, exactly the cap2/3/4 command flow.
    pub fn connect(
        transport: &'a mut dyn Transport,
        phase: Phase,
        image: &[u8],
        write_risk: bool,
    ) -> Result<Self> {
        match phase {
            Phase::Bootloader => {
                if !write_risk {
                    return Err(IdongError::WriteRiskGate);
                }
                let mut inner = RuntimeSession::new(transport);
                // flash_mcu enforces IMAGE_SIZE, the byte-exact
                // observed sequence and the readback compare itself.
                inner.flash_mcu(image)?;
                Err(IdongError::NeedsReenumeration)
            }
            Phase::Runtime => {
                let mut inner = RuntimeSession::new(transport);
                let device_id = String::from_utf8_lossy(&inner.read_device_id()?).to_string();
                let code_a = inner.read_code_a()?;
                let code_b = inner.read_code_b()?;
                let calibration = inner.read_calibration()?;
                inner.init_cmos()?;
                Ok(Session {
                    inner,
                    phase: Phase::Runtime,
                    info: SessionInfo { device_id, code_a, code_b, calibration, recoveries: 0 },
                })
            }
        }
    }

    /// The same as [`Self::connect`], but for a session that died of
    /// a self-reboot: probe first, then either resume (a runtime
    /// device answered) or re-flash + signal the re-enumeration.
    ///
    /// This mirrors the vendor engine exactly: it never tries to
    /// boot the resident image, it re-flashes on every bootloader
    /// landing (cap2 x2, cap3, cap4, cap8 - six full observations).
    pub fn recover(
        transport: &'a mut dyn Transport,
        image: &[u8],
        write_risk: bool,
        prior: SessionInfo,
    ) -> Result<Self> {
        let phase = Self::probe(transport)?;
        let mut next = Self::connect(transport, phase, image, write_risk)?;
        next.info.recoveries = prior.recoveries.saturating_add(1);
        Ok(next)
    }

    /// The read-only first contact (P2.2 live bring-up): the four
    /// EEPROM reads of the session init, nothing else.
    ///
    /// Every byte this sends on the wire is a read request the vendor
    /// engine also sends (0x0008 version + 0x0107 EEPROM reads) - no
    /// CMOS register writes, no polls, no stream. Safe against real
    /// hardware by construction: the only failure mode is a read.
    pub fn connect_readonly(transport: &mut dyn Transport) -> Result<SessionInfo> {
        let mut inner = RuntimeSession::new(&mut *transport);
        let device_id = String::from_utf8_lossy(&inner.read_device_id()?).to_string();
        let code_a = inner.read_code_a()?;
        let code_b = inner.read_code_b()?;
        let calibration = inner.read_calibration()?;
        Ok(SessionInfo { device_id, code_a, code_b, calibration, recoveries: 0 })
    }

    /// Turn 51: wrap an ALREADY-initialized transport (identity and
    /// register phase done by an earlier connect on the same transport)
    /// for the Gen-2 blob-record flow - [`Self::blob_begin`] /
    /// [`Self::poll_stream_raw`]. No wire traffic happens here.
    pub fn wrap(transport: &'a mut dyn Transport) -> Self {
        Session {
            inner: RuntimeSession::new(transport),
            phase: Phase::Runtime,
            info: SessionInfo::default(),
        }
    }

    /// One steady-state poll round (the observed cycle set). Errors
    /// mean the device went away - call [`Self::recover`] with a
    /// fresh transport.
    pub fn poll_cycle(&mut self) -> Result<()> {
        for cmd in POLL_CYCLE {
            self.inner.poll(cmd)?;
        }
        Ok(())
    }

    /// One `0x0205` stream poll (30 Hz while video runs).
    pub fn poll_stream(&mut self) -> Result<StreamPollState> {
        self.inner.poll_stream()
    }

    /// Turn 51: GET_CAL_INFO_START - opens the Gen-2 blob record flow
    /// (see [`RuntimeSession::blob_begin`]).
    pub fn blob_begin(&mut self) -> Result<()> {
        self.inner.blob_begin()
    }

    /// Turn 51: one 64-B blob-record read, keeping the raw record
    /// (see [`RuntimeSession::poll_stream_raw`]).
    pub fn poll_stream_raw(&mut self) -> Result<(StreamPollState, Vec<u8>)> {
        self.inner.poll_stream_raw()
    }

    /// The collected session info.
    pub fn info(&self) -> &SessionInfo {
        &self.info
    }

    /// The current phase (a connected session is always Runtime).
    pub fn phase(&self) -> Phase {
        self.phase.clone()
    }
}

impl Session<'_> {
    /// The re-enumeration hand-off signal as a plain bool check for
    /// transport-layer callers that map errors themselves.
    pub fn is_reenumeration_signal(err: &IdongError) -> bool {
        matches!(err, IdongError::NeedsReenumeration)
    }
}

/// The flattened MCU image the vendor flashes: exactly
/// [`IMAGE_SIZE`] bytes. `FirmwareSet::mcu_image()` produces it from
/// the vendor hex file (turn 32); this alias documents the contract.
pub fn expect_image_size() -> usize {
    IMAGE_SIZE as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::{reply, MockTransport};

    fn version_reply(v: &str) -> Vec<u8> {
        let mut b = vec![0x7F, 0x55, 0x08, 0x00, 0x01, 0x00, 0x00, 0x00];
        b.extend_from_slice(v.as_bytes());
        b.extend(std::iter::repeat_n(0, 64 - b.len()));
        b
    }

    #[test]
    fn probe_detects_both_phases() {
        // cap3 rec 24: version reply "2600"; cap8: "2619"
        let mut m = MockTransport::new(vec![reply(version_reply("2600"))]);
        assert_eq!(Session::probe(&mut m).unwrap(), Phase::Bootloader);
        let mut m = MockTransport::new(vec![reply(version_reply("2619"))]);
        assert_eq!(Session::probe(&mut m).unwrap(), Phase::Runtime);
    }

    #[test]
    fn connect_on_bootloader_flashes_then_signals_reenum() {
        // FLASH_CONFIRMED = true since the turn-41 bench run (T8 PASS
        // x2): connect on a bootloader now flashes for real and signals
        // the re-enumeration. The script is the golden cap3 shape
        // (begin ack 00 02, verify ack 00 04, the echo readback blocks,
        // key ack, launch ack - the same order the replay test walks).
        let image = [0xA5u8; IMAGE_SIZE as usize];
        // no version reply first: connect's Bootloader branch calls
        // flash_mcu directly (the phase is the caller's knowledge)
        let mut script: Vec<crate::mock::Scripted> = Vec::new();
        script.push(reply(vec![0x7F, 0x55, 0x01, 0x01, 0x01, 0x00, 0x00, 0x02]));
        script.push(reply(vec![0x7F, 0x55, 0x01, 0x02, 0x01, 0x00, 0x00, 0x04]));
        for b in image.chunks(64) {
            script.push(reply(b.to_vec()));
        }
        script.push(reply(vec![0x7F, 0x55, 0x01, 0x03, 0x01, 0x00, 0x00, 0x08]));
        script.push(reply(vec![0x7F, 0x55, 0x01, 0x04, 0x01, 0x00, 0x00, 0x00]));
        let mut m = MockTransport::new(script);
        let err = Session::connect(&mut m, Phase::Bootloader, &image, true);
        match err {
            Err(e) => assert!(
                Session::is_reenumeration_signal(&e),
                "expected the re-enumeration signal, got {e}"
            ),
            Ok(_) => panic!("expected the re-enumeration signal, got Ok"),
        }
    }

    #[test]
    fn connect_on_runtime_collects_info_and_inits() {
        // The session script (cap7 order, turn 51): device ID, code A,
        // code B, calibration, then the full vendor register phase (both
        // CMOS sensors framed 0x0004..0x0404 + the FPGA register table
        // framed 0x0003..0x0303).
        let dev = b"AB460DC8BA12C6840B49CD5786C329DD";
        let mut id33 = dev.to_vec();
        id33.push(0x50); // byte-sum checksum of the 32 chars
        let mut calib = vec![0u8; 120];
        let sum = calib.iter().fold(0u8, |a, b| a.wrapping_add(*b));
        calib.push(sum);
        let mut a5 = b"000T".to_vec();
        a5.push(0xE4);
        let mut b5 = b"2613".to_vec();
        b5.push(0xCC);
        let mut script = vec![reply(id33), reply(a5), reply(b5), reply(calib)];
        script.extend(init_cmos_script());
        let mut m = MockTransport::new(script);
        let s = Session::connect(&mut m, Phase::Runtime, &[], false).unwrap();
        let info = s.info();
        assert_eq!(info.device_id, "AB460DC8BA12C6840B49CD5786C329DD");
        assert_eq!(info.code_a, "000T");
        assert_eq!(info.code_b, "2613");
        assert_eq!(info.calibration.len(), 120);
        // The exact first writes (cap3 session order):
        // device ID read 0107 @0x0300, then code A @0x0322, ...
        assert_eq!(
            m.writes[0],
            vec![0x7F, 0x55, 0x07, 0x01, 0x00, 0x00, 0x00, 0x04, 0x03, 0x00, 0x00, 0x21]
        );
        assert_eq!(
            m.writes[1],
            vec![0x7F, 0x55, 0x07, 0x01, 0x00, 0x00, 0x00, 0x04, 0x03, 0x22, 0x00, 0x05]
        );
        // the register phase starts with the sensor-2 CMOS_CFG_START
        assert_eq!(m.writes[4], vec![0x7F, 0x55, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00]);
        assert_eq!(m.writes.len(), 4 + 26, "identity 4 + the register phase 26");
    }

    #[test]
    fn connect_readonly_sends_only_eeprom_reads() {
        // The P2.2 live bring-up entry point: the cap3 session order
        // (device ID, code A, code B, calibration) - and NOTHING
        // after it: no CMOS table writes, no polls.
        let dev = b"AB460DC8BA12C6840B49CD5786C329DD";
        let mut id33 = dev.to_vec();
        id33.push(0x50);
        let mut calib = vec![0u8; 120];
        calib.push(calib.iter().fold(0u8, |a, b| a.wrapping_add(*b)));
        let mut a5 = b"000T".to_vec();
        a5.push(0xE4);
        let mut b5 = b"2613".to_vec();
        b5.push(0xCC);
        let mut m = MockTransport::new(vec![reply(id33), reply(a5), reply(b5), reply(calib)]);
        let info = Session::connect_readonly(&mut m).unwrap();
        assert_eq!(info.device_id, "AB460DC8BA12C6840B49CD5786C329DD");
        assert_eq!(info.code_a, "000T");
        assert_eq!(info.code_b, "2613");
        assert_eq!(info.calibration.len(), 120);
        // exactly the four 0x0107 read requests, in the observed order -
        // no 0x0104 / 0x0203 / 0x0103 writes anywhere.
        assert_eq!(m.writes.len(), 4);
        for (i, w) in m.writes.iter().enumerate() {
            assert_eq!(&w[..4], &[0x7F, 0x55, 0x07, 0x01], "write {i} must be 0x0107");
        }
        assert_eq!(
            m.writes[0],
            vec![0x7F, 0x55, 0x07, 0x01, 0x00, 0x00, 0x00, 0x04, 0x03, 0x00, 0x00, 0x21]
        );
        assert_eq!(
            m.writes[1],
            vec![0x7F, 0x55, 0x07, 0x01, 0x00, 0x00, 0x00, 0x04, 0x03, 0x22, 0x00, 0x05]
        );
    }

    #[test]
    fn poll_cycle_sends_the_observed_set() {
        let dev = b"AB460DC8BA12C6840B49CD5786C329DD";
        let mut id33 = dev.to_vec();
        id33.push(0x50);
        let mut calib = vec![0u8; 120];
        calib.push(calib.iter().fold(0u8, |a, b| a.wrapping_add(*b)));
        let mut a5 = b"000T".to_vec();
        a5.push(0xE4);
        let mut b5 = b"2613".to_vec();
        b5.push(0xCC);
        let mut script = vec![reply(id33), reply(a5), reply(b5), reply(calib)];
        script.extend(init_cmos_script());
        // six poll replies
        for i in 0..6 {
            let mut rb = vec![0x7F, 0x55];
            let cmd = POLL_CYCLE[i];
            rb.extend_from_slice(&cmd.to_le_bytes());
            rb.extend_from_slice(&[0x01, 0x00, 0x00, 0x00]);
            rb.extend(std::iter::repeat_n(0, 64 - rb.len()));
            script.push(reply(rb));
        }
        let mut m = MockTransport::new(script);
        let mut s = Session::connect(&mut m, Phase::Runtime, &[], false).unwrap();
        s.poll_cycle().unwrap();
        drop(s);
        // the last six writes are the six poll commands, framed
        let tail: Vec<Vec<u8>> = m.writes[m.writes.len() - 6..].to_vec();
        for (i, w) in tail.iter().enumerate() {
            let cmd = POLL_CYCLE[i];
            assert_eq!(&w[..2], &[0x7F, 0x55]);
            assert_eq!(u16::from_le_bytes([w[2], w[3]]), cmd);
            assert!(matches!(w[4], 0x00));
        }
    }

    /// Turn 51: the golden script of the vendor register phase (cap7,
    /// t=53.0-55.7 - per sensor 0x0004, both table writes, both
    /// readback echoes, 0x0404; then 0x0003, all 0x0103 acks, all
    /// 0x0203 echoes, 0x0303).
    fn init_cmos_script() -> Vec<crate::mock::Scripted> {
        use crate::protocol::runtime::{
            CMD_CMOS_CFG_END, CMD_CMOS_CFG_START, CMD_CONFIG_END, CMD_FPGA_CFG_START, CMD_REG8,
            CMD_REG_TABLE, CMOS_REG8_CHUNKS, CMOS_TABLE_24, CMOS_TABLE_56,
        };
        let ack =
            |cmd: u16| reply(vec![0x7F, 0x55, cmd as u8, (cmd >> 8) as u8, 0x01, 0x00, 0x00, 0x00]);
        let mut script = Vec::new();
        for _sensor in [2u8, 3u8] {
            script.push(ack(CMD_CMOS_CFG_START));
            for _table in [&CMOS_TABLE_56[..], &CMOS_TABLE_24[..]] {
                script.push(ack(CMD_REG_TABLE));
            }
            for table in [&CMOS_TABLE_56[..], &CMOS_TABLE_24[..]] {
                let mut r = vec![0x7F, 0x55, 0x04, 0x02, 0x01, 0x00, 0x00, table.len() as u8];
                r.extend_from_slice(table);
                script.push(reply(r));
            }
            script.push(ack(CMD_CMOS_CFG_END));
        }
        script.push(ack(CMD_FPGA_CFG_START));
        for _chunk in CMOS_REG8_CHUNKS {
            script.push(ack(CMD_REG8));
        }
        for chunk in CMOS_REG8_CHUNKS {
            let mut r = vec![0x7F, 0x55, 0x03, 0x02, 0x01, 0x00, 0x00, chunk.len() as u8];
            r.extend_from_slice(chunk);
            script.push(reply(r));
        }
        script.push(ack(CMD_CONFIG_END));
        script
    }
}
