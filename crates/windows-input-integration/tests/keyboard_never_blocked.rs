//! Feature-Test — keys always reach the application, even when OKey is slow, fails or
//! loses its key channel.

mod common;

use common::*;
use windows_input_integration::application::{HookVerdict, InputCommand};
use windows_input_integration::domain::channel::{
    ChannelState, Tick, hook_seems_dropped, watchdog_timer_needed,
};
use windows_input_integration::domain::context::Privilege;
use windows_input_integration::domain::events::InputEvent;
use windows_input_integration::domain::profile::{DeliveryStrategy, ProfileId};
use windows_input_integration::domain::support::UnsupportedReason;

#[test]
fn xu_ly_mot_phim_vuot_5_ms_thi_phim_duoc_nhuong_nguyen_ban_va_phien_go_dat_lai() {
    let mut h = Harness::new();
    h.enter(&notepad());
    h.type_text("a");
    h.take_events();
    h.clock.cost.set(5_001);
    h.type_text("a");
    assert_eq!(
        h.content(),
        "aa",
        "the original key reached the application"
    );
    assert!(
        h.take_events()
            .contains(&InputEvent::KeyPassedThroughOnBudget)
    );
    h.clock.cost.set(0);
    h.type_text("a");
    assert_eq!(
        h.content(),
        "aaa",
        "the session was reset: no 'â' from the earlier keys"
    );
}

#[test]
fn xu_ly_dung_5_ms_van_trong_ngan_sach() {
    let mut h = Harness::new();
    h.enter(&notepad());
    h.clock.cost.set(5_000);
    h.type_text("aa");
    assert_eq!(h.content(), "â");
}

#[test]
fn gui_ky_tu_that_bai_hoan_toan_thi_phim_goc_van_toi_ung_dung() {
    let mut h = Harness::new();
    h.enter(&notepad());
    h.backend_mode.set(BackendMode::SendsNothing);
    h.type_text("aa");
    assert_eq!(h.content(), "aa");
    assert!(h.take_events().contains(&InputEvent::DeliveryFailed {
        strategy: DeliveryStrategy::BackspaceThenInsert,
        profile: ProfileId("default".into()),
    }));
}

#[test]
fn gui_ky_tu_that_bai_giua_chung_thi_dat_lai_phien_va_khong_thu_lai() {
    let mut h = Harness::new();
    h.enter(&notepad());
    h.backend_mode.set(BackendMode::SendsPart);
    h.type_text("aa");
    assert_eq!(h.plans.borrow().len(), 1, "no automatic retry");
    assert!(
        h.take_events()
            .iter()
            .any(|e| matches!(e, InputEvent::DeliveryFailed { .. }))
    );
    h.backend_mode.set(BackendMode::Works);
    h.type_text("a");
    assert_eq!(h.content(), "a", "session reset after the partial delivery");
}

#[test]
fn hook_im_lang_qua_2_giay_trong_khi_he_thong_co_input_thi_kenh_bi_coi_la_ngat() {
    assert!(hook_seems_dropped(
        Tick(12_001),
        Tick(10_000),
        Privilege::Same
    ));
    assert!(!hook_seems_dropped(
        Tick(12_000),
        Tick(10_000),
        Privilege::Same
    ));
}

#[test]
fn ung_dung_quyen_cao_o_tien_canh_khong_bi_tinh_la_mat_hook() {
    assert!(!hook_seems_dropped(
        Tick(60_000),
        Tick(10_000),
        Privilege::Higher
    ));
}

#[test]
fn may_ranh_thi_watchdog_khong_dat_timer() {
    assert!(watchdog_timer_needed(Tick(19_000), Tick(10_000)));
    assert!(!watchdog_timer_needed(Tick(30_000), Tick(10_000)));
}

#[test]
fn kenh_bi_ngat_thi_tu_gan_lai_va_bao_khoi_phuc() {
    let mut h = Harness::new();
    h.enter(&notepad());
    h.take_events();
    h.hooks.results.push_back(true);
    h.command(InputCommand::ChannelSuspected);
    assert_eq!(
        h.take_events(),
        vec![
            InputEvent::ChannelDropped,
            InputEvent::ChannelRecovered { attempts: 1 }
        ]
    );
    assert_eq!(h.pipeline.channel_state(), ChannelState::Active);
}

#[test]
fn gan_lai_toi_da_3_lan_theo_lich_0_2_10_giay_that_bai_thi_bao_nguoi_dung() {
    let mut h = Harness::new();
    h.enter(&notepad());
    h.take_events();
    h.command(InputCommand::ChannelSuspected);
    assert_eq!(h.hooks.calls, 1);
    h.wait(1_999_999);
    h.pipeline.channel_tick(&mut h.hooks);
    assert_eq!(h.hooks.calls, 1, "second attempt only after 2 s");
    h.wait(1);
    h.pipeline.channel_tick(&mut h.hooks);
    assert_eq!(h.hooks.calls, 2);
    assert_eq!(
        h.pipeline.next_channel_attempt().map(|t| t.0),
        Some(h.clock.now.get() + 10_000_000)
    );
    h.wait(10_000_000);
    h.pipeline.channel_tick(&mut h.hooks);
    assert_eq!(h.hooks.calls, 3);
    let events = h.take_events();
    assert!(
        events.contains(&InputEvent::ChannelFailed { attempts: 3 }),
        "{events:?}"
    );
    assert!(events.contains(&InputEvent::TargetUnsupported {
        reason: UnsupportedReason::ChannelFailed
    }));
    assert_eq!(h.pipeline.channel_state(), ChannelState::Failed);
    h.wait(60_000_000);
    h.pipeline.channel_tick(&mut h.hooks);
    assert_eq!(h.hooks.calls, 3, "no more automatic attempts");
}

#[test]
fn nguoi_dung_bam_thu_lai_thi_okey_gan_lai_kenh() {
    let mut h = Harness::new();
    h.enter(&notepad());
    h.command(InputCommand::ChannelSuspected);
    h.wait(2_000_000);
    h.pipeline.channel_tick(&mut h.hooks);
    h.wait(10_000_000);
    h.pipeline.channel_tick(&mut h.hooks);
    h.take_events();
    h.hooks.results.push_back(true);
    h.command(InputCommand::RetryChannel);
    let events = h.take_events();
    assert!(
        events.contains(&InputEvent::ChannelRecovered { attempts: 1 }),
        "{events:?}"
    );
    assert!(events.contains(&InputEvent::TargetSupported));
    h.type_text("aa");
    assert_eq!(h.content(), "â");
}

#[test]
fn khi_kenh_khong_hoat_dong_khong_phim_nao_bi_giu_lai() {
    let mut h = Harness::new();
    h.enter(&notepad());
    h.command(InputCommand::ChannelSuspected);
    for c in "aa ddd".chars() {
        assert_eq!(
            h.key(windows_input_integration::domain::keystroke::KeyStroke::down(kind_of(c))),
            HookVerdict::Pass
        );
    }
    assert_eq!(h.content(), "aa ddd");
    assert!(h.plans.borrow().is_empty());
}
