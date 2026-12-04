# Release signing keys

`appimage-signing-key.asc` is the public GPG key that signs the Linux AppImage
(from the first release after 2.4.0).

Fingerprint: `9F0C D464 A685 5B57 63B9  618E 5DAC 2570 9781 25CF`

Check a downloaded AppImage:

```sh
gpg --import appimage-signing-key.asc
./CHAMP_<version>_amd64.AppImage --appimage-signature
```

The second command prints the embedded signature; an empty result means the
file is unsigned.
