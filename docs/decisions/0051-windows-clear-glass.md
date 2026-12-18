---
status: proposed
date: 2026-12-18
---

# ADR 0051 — Optional Clear Glass on Windows

## Context

Fading the whole window also fades messages, icons and video. Making just the panels translucent leaves GPUI's solid root behind them.

## Decision

Offer Clear Glass in the existing Windows color scheme picker. Keep Rusty Teams as the default. Paint a single neutral tint on the root and apply lighter fills to the panes. Keep text and media opaque. Users can adjust transparency or blur the desktop behind the app. These preferences stay in the local appearance record.

Only the main, call and pop-out windows follow these settings. Notifications and sharing overlays control their own composition. At zero transparency or with Windows transparency effects disabled, the root is opaque. High contrast uses the existing solid palette.

GPUI Windows 0.3.8 adds the alpha of overlapping layers. This can make a stack of translucent panes opaque. The Windows renderer patch uses source-over blending for alpha so coverage accumulates in the same proportion as the colors.

## Consequences

Contrast depends on the desktop behind the window. For a busy desktop, lower transparency or enable blur. Select 0% to hide the desktop. Review the renderer patch on GPUI upgrades and verify it over both dark and bright backgrounds. See the [Windows build instructions](../build-windows.md#clear-glass).
