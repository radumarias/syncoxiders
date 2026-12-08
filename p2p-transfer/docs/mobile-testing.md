# Mobile release testing

Complete this checklist for the first Dioxus release and repeat it for each
subsequent release. Record the release commit, device model, OS version, and
browser version. Mark each result Pass, Fail, or N/A and link any filed bugs.

| Scenario | iOS Safari tab | iOS installed | Android Chrome tab | Android installed | Samsung Internet | Firefox Android |
| --- | --- | --- | --- | --- | --- | --- |
| Send a 1 GB file to desktop | | | | | | |
| Receive a 2 GB file from desktop | | | | | | |
| During an active transfer, switch apps for 30 seconds, then return to Oxfer. Repeat during an active transfer for 2 minutes. | | | | | | |
| During an active transfer, lock the screen for 1 minute, then unlock and return to Oxfer | | | | | | |
| Switch from Wi-Fi to cellular during a transfer | | | | | | |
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
