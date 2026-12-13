# Product

<!-- impeccable:product-schema 1 -->

## Platform

desktop

## Stack

iced 0.14 (Rust)

## Users

DeskDuck is for Windows users who listen to music while working. A producer
previews a mix in FL Studio, a developer tests sound in Godot, or a colleague
joins a call. They want to hear the other app without repeatedly reaching for
the volume mixer.

## Product Purpose

Keep music playing in the background. Lower it automatically when a chosen
app needs attention, then bring it back to its previous volume. Users should
be able to set this up quickly and leave DeskDuck running in the tray.

## Operating Context

On Windows x64, choose a music app and check the trigger apps in Controls.
Use Test Duck to preview the change. Closing the window keeps monitoring
active. Reopening DeskDuck returns to the same running instance.

Sessions shows which apps have audio sessions and their current levels.
The Log helps explain volume changes and recovery decisions. Help explains
setup, detection and timing.

## Capabilities and Constraints

- The target is one music app. Adjust only its Windows audio session. Leave
  system volume and other apps alone.
- Triggers match process names. A browser trigger can cover several tabs.
- Session activity can trigger ducking even when a stream is silent. Audio
  level lets users choose a loudness threshold instead.
- Duck to is a fraction of the target's original volume. At 25%, a target
  starting at 80% drops to 20%. Attack controls the drop, Hold delays the
  return and Release controls how quickly the music comes back.
- Preserve existing settings and pending volume recovery across restarts.
  Respect manual volume adjustments when the target returns.

## Product Principles

1. Make the first successful duck easy. Users should be able to choose apps
   and test the result before learning about thresholds or timing.
2. Make restoration dependable. Protect the user's original listening level
   through interruptions, shutdown and recovery.
3. Keep precise adjustments available. Show enough state to explain which
   app triggered ducking and what happened to the music.
4. Keep background work light. In Session activity mode, stop polling peak
   meters when Sessions is out of view.

## Accessibility & Inclusion

Pair state colors with text. Keep keyboard focus visible and bring focused
controls into view. Preserve keyboard navigation and fine adjustments.
Check reachability at the minimum window size and at 100%, 125% and 150%
Windows display scaling.

## Evidence on Hand

- [Setup and behavior](README.md)
- [Windows release verification and volume recovery](docs/release-verification.md)
- [Interface measurements and interaction checks](docs/issue-22.md)
- [DeskDuck icon](crates/deskduck-app/assets/icon.png)
