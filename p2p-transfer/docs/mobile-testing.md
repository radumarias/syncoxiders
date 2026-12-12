# Mobile release testing

Complete this checklist for the first Dioxus release and repeat it for each
subsequent release. Record the release commit, device model, OS version, and
browser version using this template for each device and browser combination.

| Release commit | Device model | OS version | Browser version | Tab or installed | Bug links and recovery notes |
| --- | --- | --- | --- | --- | --- |
| | | | | | |

Mark each scenario Pass, Fail, or N/A and link any filed bugs.

| Scenario | iOS Safari tab | iOS installed | Android Chrome tab | Android installed | Samsung Internet | Firefox Android |
| --- | --- | --- | --- | --- | --- | --- |
| Send a 1 GB file to desktop | | | | | | |
| Receive a 2 GB file from desktop | | | | | | |
| During an active transfer, switch apps for 30 seconds, then return to Oxfer. Repeat during an active transfer for 2 minutes. | | | | | | |
| During an active transfer, lock the screen for 1 minute, then unlock and return to Oxfer | | | | | | |
| During an active transfer, switch from Wi-Fi to cellular | | | | | | |
| Install the app | | | | | | |
| Share from Gallery to Oxfer | N/A | N/A | | | | |
| Share a received file to Files or Photos | | | | | | |
| Upload a drop-off, close the app, and receive it later | | | | | | |

After each app-switch, screen-lock, and Wi-Fi-to-cellular run, verify that
transfer progress resumes and the received file matches the original. Record any
user action needed to recover.

The share target and drop-off scenarios depend on
[#71](https://github.com/radumarias/syncoxiders/issues/71) and
[#73](https://github.com/radumarias/syncoxiders/issues/73), respectively.

## Browser smoke tests

From `p2p-transfer/`, install dependencies and build the app before running
the suite.

```sh
npm ci
npx playwright install --with-deps chromium webkit firefox
npm run build
npm run test:browser
```

Omit `--with-deps` if the browser system dependencies are already installed.
An existing `trunk build` output also works. To run one browser profile, use
`npm run test:browser -- --project=iphone-13`.

The PR workflow runs Home and Diags startup checks in light and dark mode
on desktop Chromium, WebKit and Firefox, plus iPhone 13, Pixel 7 and iPad Mini
profiles. The suite serves `dist/` locally. The real-device checklist above
covers OS behavior such as screen lock and network handover.
