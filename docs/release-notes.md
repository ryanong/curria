## Install

1. Download `Curria-<version>-macos-arm64.dmg` below. It needs a Mac with Apple silicon and macOS 13 or later.
2. Open the disk image and drag **Curria** onto **Applications**.

## Opening Curria the first time

Curria is free and isn't notarized by Apple, so macOS says it "cannot be verified" the first time you open it. To open it anyway:

- Open Curria once and close the warning. Then go to **System Settings → Privacy & Security**, scroll to the message about Curria, and click **Open Anyway**.
- Or, in Terminal: `xattr -dr com.apple.quarantine /Applications/Curria.app`

On macOS 14 and earlier, you can also right-click Curria in Applications and choose **Open**.

## Model

The first time Curria analyses music, it downloads its listening model from Hugging Face, about 2.2 GB, and checks each file. After that it works offline. The model is for non-commercial use only. See the README for its source and licence.

---
