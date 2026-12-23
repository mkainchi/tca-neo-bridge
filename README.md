<p align="center">
  <img src="docs/images/tca-neo-bridge-logo.png" alt="TCA-NEO bridge logo" width="180">
</p>

# TCA-NEO bridge

Fly **ACE COMBAT 8** with a **Thrustmaster TCA Sidestick Airbus Edition** and **TCA Quadrant Eng 1&2**, using the game’s **native HOTAS controls**.

ACE COMBAT 8 supports the Thrustmaster T.Flight Hotas NEO, but not the TCA Airbus Edition. TCA-NEO bridge is a small Windows tray app with a user-mode driver. It presents your TCA to Windows as a virtual T.Flight Hotas NEO, so the game uses its NEO profile, with a separate throttle, a camera mini-stick and native button actions. You choose which TCA control drives which NEO control on a visual mapping page.

> **Status (October 2026):** the Thrustmaster SDK recognises the virtual NEO and reads it correctly, including in ten-minute runs and with live TCA input. We’re still checking it in ACE COMBAT 8 itself, so please report your results in Issues. See [docs/ENGINEERING.md](docs/ENGINEERING.md) for the test evidence and known issues.

Not affiliated with Thrustmaster/Guillemot, Bandai Namco or Microsoft. See [Trademarks](#licence-and-trademarks).

## Another Thrustmaster HOTAS?

<img src="docs/images/any-tm-hotas-experimental-bridge-logo.png" alt="Any-TM-HOTAS experimental bridge logo" width="96" align="right">

This bridge supports only the TCA Airbus sidestick and quadrant. For a T.16000M (+ TWCS), HOTAS Warthog, T.Flight Hotas X / 4 / One, TCA Boeing or another Thrustmaster HOTAS, try the **Any-TM-HOTAS experimental bridge**.

- **It’s untested.** The maintainer owns only the TCA Airbus pair, so players are the testers.
- **Download** the `any-tm-hotas-experimental-bridge-…` zip marked **Pre-release** from [Releases](https://github.com/mkainchi/tca-neo-bridge/releases). It installs beside this bridge and never changes this bridge’s settings.
- **Read** the [guide for players](https://github.com/mkainchi/tca-neo-bridge/blob/release/any-tm-hotas-experimental-bridge/docs/EXPERIMENTAL-ANY-HOTAS.md) first.
- **Report** how it went with a [HOTAS test report](https://github.com/mkainchi/tca-neo-bridge/issues/new?template=hotas-test-report.yml), even if everything worked.
- **Improve it** on the [`release/any-tm-hotas-experimental-bridge`](https://github.com/mkainchi/tca-neo-bridge/tree/release/any-tm-hotas-experimental-bridge) branch. [CONTRIBUTING.md](CONTRIBUTING.md) explains how.

## How it works

```text
TCA Sidestick + Quadrant ─► TCA-NEO bridge (tray app) ─► virtual NEO driver ─► ACE COMBAT 8
       (hidden from the game by HidHide)       your mapping          (user mode)
```

- The tray app reads your TCA, applies your mapping and sends the result to the driver as NEO input.
- **HidHide** hides your TCA from the game while the bridge emulates, so the game sees only the virtual NEO.
- The driver is a **user-mode** (UMDF) driver built from Microsoft’s open-source sample. Your own PC signs it during installation with a single-use certificate, then deletes the certificate’s private key immediately. See [SECURITY.md](SECURITY.md).

## Prerequisites

- **Windows 11 x64**, build 22000 or later.
- **TCA Sidestick Airbus Edition** (Pilot or Copilot) and **TCA Quadrant Eng 1&2**, both connected by USB. You don’t need any Thrustmaster software.
- **[HidHide](https://github.com/nefarius/HidHide/releases)** by Nefarius. Restart your PC if its installer asks. Keep Steam out of its Applications list, and keep “inverse application cloak” off.
- **Administrator rights**, to install the driver and create the virtual NEO.
- **ACE COMBAT 8**. If you play through Steam, **disable Steam Input** for the game so Steam doesn’t remap the NEO.

## Installation

1. Download `tca-neo-bridge-<version>-x64.zip` from [Releases](https://github.com/mkainchi/tca-neo-bridge/releases). Run `Get-FileHash tca-neo-bridge-<version>-x64.zip` in PowerShell and compare the result with the `.sha256` file published next to it to check the download.
2. Extract the zip to a permanent folder, such as `C:\Tools\tca-neo-bridge`. Keep `neo-daemon.exe`, `neo-config.exe` and the `driver` folder together.
3. Right-click `neo-daemon.exe` and choose **Run as administrator**. A cyan bridge icon appears in the notification area. Its tooltip shows “TCA-NEO bridge” and the current status.
4. Right-click the icon, choose **Install driver…** and approve the Windows prompt. A window shows the steps, then a notification says “Driver installed”. The log is `%LOCALAPPDATA%\tca-neo-bridge\driver-install.log`.

## Usage

1. **Close Steam and the game.**
2. Right-click the tray icon and choose **Start emulation**. The tooltip shows *Emulating*.
3. Start Steam and ACE COMBAT 8. The game should list the controller as a T.Flight Hotas NEO and use its HOTAS controls.
4. Choose **Stop emulation** or **Quit** when you’re done. Both release every control, remove the virtual NEO and restore HidHide’s previous settings.

### Tray menu

The icon’s badge shows the emulation status:

| Badge | Status |
| --- | --- |
| Grey hollow circle | Idle |
| Amber dots | Starting or stopping |
| Green check | Emulating |
| Red exclamation mark | Error |

Hover over the icon to read the full status or error message.

| Item | What it does |
| --- | --- |
| Start emulation / Stop emulation | Hides your TCA from the game and creates the virtual NEO, or undoes both. |
| Pause input / Resume input | Releases every control and sends no input to the game until you resume. Available while emulating. The tooltip shows *input paused*. You can also use a button combo on your TCA (see *Buttons & helpers*). |
| Configure… | Opens the configuration window (`neo-config.exe`), or brings it to the front if it’s already open. You can also double-click the icon. Quit closes the window. |
| Profile ▸ | Lists your saved profiles, with a check beside the active one. Choose one to switch to it, even mid-flight. A notification confirms the switch. This item appears once you’ve saved a profile under a name. |
| Install driver… / Reinstall driver… | Installs the driver, or replaces it with a freshly signed copy. Available while not emulating. The item reads **Installing driver…** while it works, and a notification reports the result. |
| Quit | Stops emulation and exits. |

### The configuration window

The configuration window is a native Windows app that talks only to the bridge on this computer. It fits windows of 1280 × 800 and larger without scrolling.

- **Header:** shows the bridge’s status and whether the virtual NEO is on. In a window at least 1500 wide, it also shows whether your TCA is connected and hidden by HidHide. The **Profile** menu and **Print cheat sheet** are on the right.
- **Left rail:** switches between six pages, **Mapping**, **Flight axes**, **Throttle**, **Camera & head**, **Buttons & helpers** and **Live**. It shows **Live input** while the previews follow your TCA, and **Idle** otherwise.
- **Bottom bar:** holds **Try in game**, **Discard**, **Reset to defaults** and **Save settings** on the four settings pages.

**Every preview is live.** While you emulate, each page follows your TCA straight away and uses your unsaved settings. The curve dot and meters follow the stick, the needle follows the throttle lever, and the camera graph shows how long you hold the hat. Test controls replace the live input when emulation is stopped.

### Mapping

![Mapping page: sidestick button 1 selected, its press being changed from NEO 1 (Gun) to NEO 2 (Missile) and POV up, as a pulse](docs/images/app-mapping.png)

The left panel shows the TCA sidestick and quadrant. Switch **L / R** for a left- or right-hand setup. The middle panel shows a T.Flight Hotas NEO with its numbered buttons and POV hat. The right panel has three tabs:

- **Selected control** shows and edits the mapping of the control you pick.
- **NEO buttons** lists NEO buttons 1–15 with their ACE COMBAT 8 actions, the TCA controls that feed them, and the NEO axes.
- **Log** keeps a record of every change you record.

To change a mapping:

1. **Click a TCA control,** or press it while emulating. Its current NEO targets light up.
2. **Click NEO buttons or POV arrows** to build the new mapping. A blue ring means kept, a yellow ring means added and a red dashed ring means removed.
3. **Choose Record mapping.** The change applies immediately, even while emulating.

With nothing selected, click a NEO control or a row of the NEO buttons table to highlight every TCA control that feeds it.

**Behaviour** sets how the control drives its NEO targets. A small timeline shows what the game receives, and the behaviour is recorded with the mapping.

| Behaviour | What the game receives |
| --- | --- |
| Hold | A press for as long as you hold the control. |
| Pulse | One short press when the control turns on. |
| On change | One short press each time the control moves, on and off. |
| Toggle | A press that each push turns on or off. |
| Repeat | Short presses, repeated while you hold the control. |

Three tiles at the top of the tab pick which action your NEO clicks change. Each one shows its current mapping.

- **Press** follows the behaviour above.
- **Long press** sends its targets instead of the press once you’ve held the control for the long-press time, until you release it.
- **Double tap** sends one short press when you tap twice within the double-tap window.

When a long press or double tap is set, a single tap is sent as one short press after you release the control and the double-tap window has passed.

**Normal / Shift** picks the layer you’re mapping, once you’ve set a shift control (see *Buttons & helpers*). While you hold the shift control, controls with a shift-layer mapping send it. The others keep their normal mapping.

**Hat drives** sets what the sidestick hat does:

- **Camera** moves the NEO mini-stick. This is the default.
- **Mapped** lets you map the hat’s four directions like buttons. The camera then gets no input.

The quadrant’s detent states (9–16) and add-on inputs (17–31) are below **Hat drives**.

### Settings pages

![Flight axes page: the roll response curve following the live stick, with every axis raw and sent](docs/images/app-settings.png)

Changes on these pages stay unsaved until you choose **Save settings**. **Try in game** runs them in the current emulation without saving, and the header shows *Previewing unsaved*. **Discard**, leaving the settings pages or stopping emulation takes you back to the saved profile.

**Flight axes**

| Setting | Meaning |
| --- | --- |
| Roll, Pitch, Yaw | Picks the axis you’re tuning. **Copy** applies its settings to the other axes named on the button. |
| Deadzone | Stick travel ignored around centre. |
| Full deflection at | Stick travel that already gives 100% output. |
| Anti-deadzone | The smallest output past the deadzone. Use it to beat the game’s own deadzone. |
| Curve | Positive values soften the centre for fine aim. Negative values sharpen it. |
| Smoothing | Filters jitter. The page shows the delay it adds, in milliseconds. |
| Yaw source | **Twist** is the default. **Off** sends no yaw. **Lever diff.** yaws towards the back lever when you push one quadrant lever ahead of the other, and the throttle follows the average of both. |
| Invert | Reverses roll, pitch or yaw. |

The curve graph redraws as you drag. A dot shows where the stick lands, and **All axes** shows each flight axis raw and as sent. Drag the test input when you’re not emulating.

**Throttle**

| Setting | Meaning |
| --- | --- |
| Linear | Maps lever travel straight to the NEO throttle. |
| Detents | Follows ACE COMBAT. Below **Idle** brakes fully, within the **Cruise band** around **CL** cruises, and from **Boost** boosts fully, with smooth ramps in between. While emulating, put the lever in each detent and choose **Capture**. The sidestick slider stays linear. |
| Throttle lever | Picks the left or right quadrant lever. It shares the throttle with the sidestick slider, and the last one you move takes over. |
| Invert throttle | Reverses the throttle. |
| High-G from split levers | Holds NEO 5 (High-G) while one quadrant lever is at or above the forward threshold and the other is at or below the back threshold. Thresholds are lever travel, from 0% at idle to 100% fully forward. The throttle follows the forward lever with the same response. Live bars show both levers against the thresholds, even before you save. |

**Camera & head**

| Setting | Meaning |
| --- | --- |
| Strength | How far the hat moves the NEO mini-stick. |
| Ramp | The time the camera takes to reach full strength. 0 is instant. The graph draws your current hold as it happens. |
| Use full strength after a long press | Lets you look all the way round by holding the hat. |
| Hat + spare lever | Lets the quadrant lever that isn’t your throttle pan the camera. The hat takes over while pressed. |
| Head tracking | See [Head tracking](#head-tracking). |

**Buttons & helpers**

| Setting | Meaning |
| --- | --- |
| Precision aiming | Scales roll, pitch and yaw down for fine aim while you hold the chosen control, to 50% by default. Choose **Press a control…**, then press the control on your TCA. |
| Shift layer | Makes the other controls use their shift-layer mappings while you hold the chosen control. The shift control’s own mapping isn’t sent. |
| Pause input | Pauses and resumes input when you press up to four controls together, like the tray item. Choose **Record combo…**, press the controls, then choose **Done**. |
| Next profile | Switches to the next saved profile, in name order, when you press its combo. |
| Safe start | Keeps the throttle at centre when emulation starts or your TCA reconnects, until the active lever or slider reaches or crosses centre. A lever left fully forward or at idle then can’t launch you at full power or full brake. On by default. |
| Timing | Sets the long-press time, double-tap window, repeat interval and pulse length, in milliseconds. A timeline draws your last 3 seconds of presses and shows whether each reads as a tap, long press or double tap. |

Split-lever High-G, the spare camera lever and lever-difference yaw all use the quadrant levers, so only one of them can be on. When you turn one on, the bridge turns the others off and tells you.

Profiles saved by version 0.2.x are upgraded when loaded. Their single deadzone becomes each axis’s deadzone, and every control keeps holding its NEO button as before.

### Head tracking

You can look around with your head through [OpenTrack](https://github.com/opentrack/opentrack), using TrackIR, a webcam or a phone.

1. On **Camera & head**, turn on **Look around with your head through OpenTrack** and save.
2. In OpenTrack, set the output to **UDP over network**, the remote IP to `127.0.0.1` and the port to the one shown (4242 by default).
3. Start tracking in OpenTrack, then start emulation. The status on the page shows whether data arrives.

- Head yaw and pitch move the NEO camera through their own deadzone and curve. The camera reaches full deflection at the look ranges you set.
- Turn on **Invert L / R** or **Invert U / D** if the camera moves the wrong way.
- The hat still works and takes over while pressed. If OpenTrack sends nothing for longer than **Timeout**, the hat controls the camera again.
- Changes to the port, and turning head tracking on or off, take effect the next time emulation starts.
- The bridge listens on this computer only.

### If the TCA disconnects

The virtual NEO stays, so the game keeps its controller. The bridge releases every control at once, shows a notification and looks for your TCA every second. The header shows **TCA: reconnecting…** meanwhile.

When your TCA returns, even on another USB port, the bridge hides it from the game again and shows another notification. If safe start is on, move the throttle to centre once. Emulation stops only if the bridge can’t hide your TCA again.

### Launch warnings

When emulation starts, the bridge warns you if Steam was already running or if Steam Input is on for ACE COMBAT 8. It doesn’t change anything in Steam. The warnings appear as notifications and in a strip under the header of the configuration window. **Dismiss** hides the strip until the warnings change.

### Live

![Live page: raw TCA input next to what the NEO receives, the bridge state and the NEO buttons](docs/images/app-live.png)

While you emulate, the **Live** page shows each axis as raw TCA input above what the NEO receives, so you can see the effect of your curves, detents and camera settings in flight. It also shows:

- the bridge’s state: throttle armed or waiting for centre, precision, shift, input paused and preview;
- the TCA controls you’re pressing;
- the 15 NEO buttons, lit as they’re sent, and the POV.

### Profiles and cheat sheet

![Profile menu: the saved profiles with the active one marked, Save as, Import, Export and Delete](docs/images/app-profiles.png)

The **Profile** menu in the header lists your saved profiles. Choose one to switch to it. Save or discard your unsaved settings first.

- **Save as** stores the saved settings under a name (letters, digits, spaces, `_` and `-`) and makes that profile active.
- **Import…** opens a profile JSON file that someone shared. The bridge checks it, upgrades it if it’s older, and makes it your current settings. Save it under a name to keep it.
- **Export** writes the saved settings to a JSON file you choose.
- **Delete** removes the active profile after a second click. Your current settings stay as they are.

You can also switch profiles in flight, with a **Next profile** combo (see *Buttons & helpers*) or the tray’s **Profile** menu.

**Print cheat sheet** opens an A4 page of the saved profile in your browser, ready to print. It lists every mapped control with its press, long press, double tap and shift-layer action, plus the axes, the helpers and the timings.

### Default mapping

| TCA | NEO | ACE COMBAT 8 action |
| --- | --- | --- |
| Sidestick buttons 1–15 | NEO buttons 1–15 (same numbers) | 1 Gun · 2 Missile · 3 Weapon select · 4 Target select · 5 High-G · 6 Autopilot · 7 Flares · 8 View · 9 Radar · 10 Gear · 12 Pause/menu |
| Quadrant lever buttons 1, 2 | 5 | High-G |
| Quadrant ENG 1/2 switches (3, 4) and button 6 | 6 | Autopilot |
| Quadrant button 5 | 9 | Radar |
| Quadrant mode selector (7, 8) | 7, 8 | Flares, View |
| Sidestick stick, twist | X/Y, Rz | Roll/pitch, yaw |
| Left quadrant lever or sidestick slider | Z | Throttle |
| Sidestick hat | Rx/Ry mini-stick | Camera |
| Levers split (one ≥ 75%, other ≤ 25%) | 5 | High-G |

The ENG switches and the mode selector stay in position, so by default they don’t hold their NEO buttons:

- The ENG switches use **On change**. Turning one on sends one short Autopilot press, and turning it off sends another.
- The mode selector uses **Pulse**. Moving it to position 7 gives one burst of flares instead of a stream.

Change this with **Behaviour** on the Mapping page. To restore this table, with safe start on and a linear throttle, choose **Reset to defaults** on a settings page, then **Save settings**.

## Files and data

The bridge keeps everything for your Windows user in `%LOCALAPPDATA%\tca-neo-bridge`:

| File | What it holds |
| --- | --- |
| `config.json` | Your current settings and mappings. |
| `profiles\` | Your named profiles (`<name>.json`) and `active.txt`, the name of the active one. |
| `label-map.json` | The mapping changes shown on the **Log** tab. |
| `neo-daemon.log` | Status changes and errors, never device paths or serial numbers. |
| `neo-config.log` | What failed and where, if the configuration window closed because of an internal error. |
| `driver-install.log` | The steps of the last driver installations. |
| `hidhide-session.json` | What to restore in HidHide after an interruption. It exists only while emulating. |

**Print cheat sheet** writes `tca-neo-bridge-cheat-sheet.html` to your temporary folder (`%TEMP%`) and opens it from there.

Run `neo-daemon.exe --data <folder>` to use another folder.

## Troubleshooting

| Symptom | What to do |
| --- | --- |
| “The virtual NEO couldn’t start” or “The virtual NEO didn’t appear in time” | Choose **Install driver…** or **Reinstall driver…** in the tray menu, then start emulation again. |
| “The bridge needs administrator rights to create the virtual NEO” | Quit the bridge, then right-click `neo-daemon.exe` and choose **Run as administrator**. |
| Windows blocked a file, or nothing opens when you start the bridge | First check whether the bridge’s icon is already in the notification area. If it isn’t, Smart App Control or a work PC’s security policy may have blocked a file. In Event Viewer, open **Applications and Services Logs › Microsoft › Windows › CodeIntegrity › Operational** and find event 3077. Open a [bug report](https://github.com/mkainchi/tca-neo-bridge/issues/new?template=bug-report.yml) with the name of the file it lists. We don’t have a fix for this yet. |
| Nothing opens, and Event Viewer shows no event 3077 | The bridge closes without a message when it can’t read `config.json`. Rename that file (see *Files and data*), then start the bridge again. It starts with the default settings. |
| The bridge isn’t in HidHide’s Applications list | The bridge adds itself when emulation starts and removes itself when emulation stops. You don’t need to add it yourself. |
| Any other HidHide message | Follow the message, then start emulation again. If it comes back, open a [bug report](https://github.com/mkainchi/tca-neo-bridge/issues/new?template=bug-report.yml) and attach `neo-daemon.log`. |
| “Connect exactly one supported TCA sidestick and one Quadrant Eng 1&2” | Plug in one sidestick and one quadrant, and unplug any others. If you use another Thrustmaster HOTAS, see [Another Thrustmaster HOTAS?](#another-thrustmaster-hotas) |
| A control is “stuck” | A quadrant switch set to **Hold** is resting in an active position. On the Mapping page, set its **Behaviour** to **On change**. See *Default mapping*. |
| The throttle does nothing after starting | Safe start is waiting. Move the throttle lever or the sidestick slider to centre once. |
| The aircraft is too twitchy or too sluggish | Tune that axis’s curve and deadzone on the **Flight axes** page. Check them with **Try in game**, then save. |
| The game sees your TCA as well | Start emulation **before** you start Steam and the game. The bridge warns you if Steam was already running. |
| “Steam Input is on for ACE COMBAT 8” | In Steam, open the game’s **Properties › Controller** and choose **Disable Steam Input**. |
| “Head tracking couldn’t listen on UDP port …” | Another program may be using that port. Choose another **UDP port** on the **Camera & head** page and in OpenTrack, then start emulation again. |
| The camera moves the wrong way with head tracking | Turn on **Invert L / R** or **Invert U / D** on the **Camera & head** page. |
| The configuration window doesn’t open | If a notification says `neo-config.exe` is missing or couldn’t start, extract the release package again and keep `neo-config.exe` beside `neo-daemon.exe`. |
| The configuration window closed because of an internal error | Open a [bug report](https://github.com/mkainchi/tca-neo-bridge/issues/new?template=bug-report.yml) and attach `neo-config.log` (see *Files and data*). |
| Something else | [Open an issue](https://github.com/mkainchi/tca-neo-bridge/issues/new) and attach `neo-daemon.log` and `driver-install.log` (see *Files and data*). |

## Uninstall

1. Right-click the tray icon and choose **Quit**.
2. Right-click **Start** and choose **Terminal (Admin)**, then run the uninstall script from the program folder. It removes the driver package and its certificate:

   ```powershell
   powershell -ExecutionPolicy Bypass -File C:\Tools\tca-neo-bridge\driver\uninstall-driver.ps1
   ```

   Replace `C:\Tools\tca-neo-bridge` with your program folder.
3. Delete the program folder. Also delete `%LOCALAPPDATA%\tca-neo-bridge` if you don’t want to keep your settings and profiles.

## Building from source

You need Rust, Visual Studio Build Tools and the Windows Driver Kit. [docs/BUILDING.md](docs/BUILDING.md) has the steps. The repository enforces 100% test coverage. [docs/ENGINEERING.md](docs/ENGINEERING.md) describes how the project was designed, researched and verified.

## Licence and trademarks

- **Code and docs:** MIT; see [LICENSE](LICENSE).
- **Driver:** `driver/neohid.c`, `neohid.h` and `neohid.inx` derive from Microsoft’s `vhidmini2` sample and are under the Microsoft Public License ([driver/LICENSE-MS-PL.txt](driver/LICENSE-MS-PL.txt)).
- **Third-party components:** see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
- **No proprietary code:** no proprietary source code was used in this project. Every source file was written for it or comes from the open-source projects listed above. It contains no Thrustmaster, Guillemot or Bandai Namco software, firmware, SDK or artwork. Vendor software was only observed to learn the interface the game expects; see [docs/ENGINEERING.md](docs/ENGINEERING.md).

Thrustmaster, T.Flight, TCA and T.A320 are trademarks of Guillemot Corporation. ACE COMBAT is a trademark of Bandai Namco Entertainment. They are used only to describe compatibility. This project is not affiliated with, endorsed by or supported by these companies.
