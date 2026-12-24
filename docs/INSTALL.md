# Installing Quillstead

Quillstead runs on 64-bit Windows 10 and 11. Download the installer from the [releases page](https://github.com/fabwaseem/quillstead/releases). The builds are **not signed** with a paid certificate, so Windows will warn you. Check the download first if you want to be sure of it.

## Check the download

Every release has a file `SHA256SUMS.txt`. Work out the checksum of your download and compare it with the line for that file.

```powershell
Get-FileHash .\Quillstead_0.1.1_x64-setup.exe
```

If the two differ, delete the file and download it again.

## Windows 10 and 11

1. Run `Quillstead_0.1.1_x64-setup.exe`.
2. If you see "Windows protected your PC", choose **More info**, then **Run anyway**.
3. It installs for your account only and needs no administrator.

If your PC has no WebView2, the installer downloads it from Microsoft. Windows 11 has it already.

## Where your things are

| | Folder |
|---|---|
| Books | `Documents\Quillstead` |
| Settings and backups | `%APPDATA%\com.quillstead.desktop` |

## Removing it

Uninstall it as you would any other program. Your books stay where they are. Delete the settings folder above yourself if you want the backups gone too.
