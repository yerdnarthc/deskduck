use muscduck_core::{
    UpdateAsset, UpdateChannel, UpdateManifest, channel_for_version, is_newer_release,
    select_manifest_asset_url,
};

fn sample_manifest(version: &str, channel: UpdateChannel) -> UpdateManifest {
    UpdateManifest {
        version: version.to_owned(),
        prerelease: channel == UpdateChannel::Prerelease,
        release_url: format!("https://github.com/yerdnarthc/muscduck/releases/tag/v{version}"),
        published_at: "2026-12-14T00:00:00Z".to_owned(),
        installer: UpdateAsset {
            name: format!("MuscDuck-{version}-Setup.exe"),
            url: format!(
                "https://github.com/yerdnarthc/muscduck/releases/download/v{version}/MuscDuck-{version}-Setup.exe"
            ),
            sha256: "a".repeat(64),
        },
        portable: UpdateAsset {
            name: format!("MuscDuck-{version}-portable.exe"),
            url: format!(
                "https://github.com/yerdnarthc/muscduck/releases/download/v{version}/MuscDuck-{version}-portable.exe"
            ),
            sha256: "b".repeat(64),
        },
    }
}

#[test]
fn manifest_deserializes_generate_update_manifest_contract() {
    let json = r#"{
        "version": "2.0.0-beta.4",
        "prerelease": true,
        "release_url": "https://github.com/yerdnarthc/muscduck/releases/tag/v2.0.0-beta.4",
        "published_at": "2026-12-14T10:30:00Z",
        "installer": {
            "name": "MuscDuck-2.0.0-beta.4-Setup.exe",
            "url": "https://github.com/yerdnarthc/muscduck/releases/download/v2.0.0-beta.4/MuscDuck-2.0.0-beta.4-Setup.exe",
            "sha256": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
        },
        "portable": {
            "name": "MuscDuck-2.0.0-beta.4-portable.exe",
            "url": "https://github.com/yerdnarthc/muscduck/releases/download/v2.0.0-beta.4/MuscDuck-2.0.0-beta.4-portable.exe",
            "sha256": "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210"
        }
    }"#;

    let manifest = UpdateManifest::from_json(json).expect("valid manifest JSON");
    assert_eq!(manifest.version, "2.0.0-beta.4");
    assert!(manifest.prerelease, "expected prerelease flag to be true");
    assert_eq!(
        manifest.release_url,
        "https://github.com/yerdnarthc/muscduck/releases/tag/v2.0.0-beta.4"
    );
    assert_eq!(manifest.published_at, "2026-12-14T10:30:00Z");
    assert_eq!(manifest.installer.name, "MuscDuck-2.0.0-beta.4-Setup.exe");
    assert_eq!(
        manifest.installer.sha256,
        "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
    );
    assert_eq!(manifest.portable.name, "MuscDuck-2.0.0-beta.4-portable.exe");
    assert_eq!(
        manifest.portable.sha256,
        "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210"
    );

    assert!(
        UpdateManifest::from_json(r#"{ "version": "2.0.0" }"#).is_err(),
        "incomplete manifest must fail deserialization"
    );
}

#[test]
fn channel_for_version_distinguishes_stable_and_prerelease() {
    assert_eq!(channel_for_version("2.0.0").unwrap(), UpdateChannel::Stable);
    assert_eq!(
        channel_for_version("2.0.0-beta.3").unwrap(),
        UpdateChannel::Prerelease
    );
    assert!(
        channel_for_version("not-a-version").is_err(),
        "invalid semver must return an error"
    );
}

#[test]
fn semver_comparison_covers_all_channel_transitions() {
    // Stable -> newer stable
    assert!(
        is_newer_release("2.0.0", &sample_manifest("2.0.1", UpdateChannel::Stable)).unwrap(),
        "stable should accept newer patch"
    );
    assert!(
        is_newer_release("2.0.0", &sample_manifest("2.1.0", UpdateChannel::Stable)).unwrap(),
        "stable should accept newer minor"
    );
    assert!(
        is_newer_release("2.0.0", &sample_manifest("3.0.0", UpdateChannel::Stable)).unwrap(),
        "stable should accept newer major"
    );

    // Stable ignores prereleases
    assert!(
        !is_newer_release(
            "2.0.0",
            &sample_manifest("2.1.0-beta.1", UpdateChannel::Prerelease)
        )
        .unwrap(),
        "stable must ignore prerelease manifest"
    );
    assert!(
        !is_newer_release(
            "2.0.0",
            &sample_manifest("2.1.0-beta.1", UpdateChannel::Stable)
        )
        .unwrap(),
        "stable must ignore prerelease semver tag even if prerelease bool is false"
    );
    assert!(
        !is_newer_release(
            "2.0.0",
            &sample_manifest("2.0.1", UpdateChannel::Prerelease)
        )
        .unwrap(),
        "stable must ignore manifest marked prerelease=true"
    );

    // Beta -> newer beta
    assert!(
        is_newer_release(
            "2.0.0-beta.3",
            &sample_manifest("2.0.0-beta.4", UpdateChannel::Prerelease)
        )
        .unwrap(),
        "beta should accept newer beta"
    );
    assert!(
        is_newer_release(
            "2.0.0-beta.9",
            &sample_manifest("2.0.0-beta.10", UpdateChannel::Prerelease)
        )
        .unwrap(),
        "beta numeric ordering should treat beta.10 as newer than beta.9"
    );

    // Beta -> stable graduation
    assert!(
        is_newer_release(
            "2.0.0-beta.3",
            &sample_manifest("2.0.0", UpdateChannel::Stable)
        )
        .unwrap(),
        "beta should graduate to stable 2.0.0"
    );

    // Equal versions rejected
    assert!(
        !is_newer_release("2.0.0", &sample_manifest("2.0.0", UpdateChannel::Stable)).unwrap(),
        "equal stable version must be rejected"
    );
    assert!(
        !is_newer_release(
            "2.0.0-beta.3",
            &sample_manifest("2.0.0-beta.3", UpdateChannel::Prerelease)
        )
        .unwrap(),
        "equal beta version must be rejected"
    );

    // Older versions rejected
    assert!(
        !is_newer_release("2.0.1", &sample_manifest("2.0.0", UpdateChannel::Stable)).unwrap(),
        "older stable version must be rejected"
    );
    assert!(
        !is_newer_release(
            "2.0.0",
            &sample_manifest("2.0.0-beta.3", UpdateChannel::Prerelease)
        )
        .unwrap(),
        "stable must reject older beta"
    );
    assert!(
        !is_newer_release(
            "2.0.0-beta.4",
            &sample_manifest("2.0.0-beta.3", UpdateChannel::Prerelease)
        )
        .unwrap(),
        "beta must reject older beta"
    );
}

#[test]
fn select_manifest_asset_url_skips_drafts_and_missing_assets() {
    let releases = r#"[
        {
            "draft": true,
            "assets": [
                {
                    "name": "update-manifest.json",
                    "browser_download_url": "https://example.invalid/draft/update-manifest.json"
                }
            ]
        },
        {
            "draft": false,
            "assets": [
                {
                    "name": "MuscDuck.exe",
                    "browser_download_url": "https://example.invalid/no-manifest/MuscDuck.exe"
                }
            ]
        },
        {
            "draft": false,
            "assets": [
                {
                    "name": "update-manifest.json",
                    "browser_download_url": "https://github.com/yerdnarthc/muscduck/releases/download/v2.0.0-beta.4/update-manifest.json"
                }
            ]
        }
    ]"#;

    let url = select_manifest_asset_url(releases).expect("valid releases JSON");
    assert_eq!(
        url.as_deref(),
        Some(
            "https://github.com/yerdnarthc/muscduck/releases/download/v2.0.0-beta.4/update-manifest.json"
        )
    );

    let none = select_manifest_asset_url("[]").expect("empty releases array");
    assert_eq!(none, None);
}
