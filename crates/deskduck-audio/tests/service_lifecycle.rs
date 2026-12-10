use std::time::Duration;

use deskduck_audio::{AudioEvent, AudioService, MeterDemand, deskduck_core::AppSettings};

#[test]
fn audio_service_spawns_emits_initial_sessions_and_shuts_down_cleanly() {
    let settings = AppSettings::default();
    let (mut service, events) =
        AudioService::spawn(settings.clone()).expect("MTA COM audio service should spawn");

    let mut saw_sessions = false;
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while let Ok(event) = events.recv_deadline(deadline) {
        if let AudioEvent::SessionsChanged { sessions, .. } = event {
            for session in &sessions {
                if session.pid != 0 {
                    assert!(
                        !session.is_system_sounds,
                        "non-zero PID {} must not be classified as System Sounds",
                        session.pid
                    );
                    assert_ne!(
                        session.process_name.as_str(),
                        "System",
                        "non-zero PID {} must resolve to its real process name",
                        session.pid
                    );
                }
            }
            saw_sessions = true;
            break;
        }
    }
    assert!(
        saw_sessions,
        "expected initial AudioEvent::SessionsChanged after spawn"
    );

    service
        .set_meter_demand(MeterDemand::Active)
        .expect("enabling meter demand should succeed");
    service
        .set_meter_demand(MeterDemand::Idle)
        .expect("disabling meter demand should succeed");
    service
        .update_settings(settings)
        .expect("updating settings should succeed");

    service.shutdown();
}
