"""Render distribution channel manifests (Flathub, Winget, Homebrew Cask) from release assets."""

import argparse
import hashlib
import json
import tarfile
from pathlib import Path

from release import APP_ID, ROOT, check


def sha256_file(path: Path) -> str:
    if not path.is_file():
        raise ValueError(f"Missing release asset: {path}")
    with path.open("rb") as handle:
        return hashlib.file_digest(handle, "sha256").hexdigest()


def render_flathub(version: str, source_sha256: str, root: Path = ROOT, source_url: str | None = None) -> dict:
    if len(source_sha256) != 64:
        raise ValueError("Source archive SHA-256 must be 64 hex characters")
    manifest = json.loads((root / f"packaging/flatpak/{APP_ID}.json").read_text())
    manifest["sdk-extensions"] = ["org.freedesktop.Sdk.Extension.rust-stable"]
    manifest["build-options"] = {
        "append-path": "/usr/lib/sdk/rust-stable/bin",
        "env": {
            "CARGO_HOME": "/run/build/oddeinr/cargo",
        },
    }
    url = source_url or (
        f"https://github.com/OddEinR/OddEinR-s-Fork-of-YouTFast/releases/download/v{version}/"
        f"oddeinr-v{version}-source-with-dependencies.tar.gz"
    )
    for module in manifest["modules"]:
        if module["name"] == "oddeinr":
            module["build-commands"] = [
                "cargo build --release --locked --offline",
                "install -Dm755 target/release/oddeinr /app/bin/oddeinr",
                *module["build-commands"][1:],
            ]
            module["sources"] = [
                {
                    "type": "archive",
                    "url": url,
                    "sha256": source_sha256,
                }
            ]
            break
    else:
        raise ValueError("oddeinr module not found in Flatpak manifest")
    return manifest


def render_winget(version: str, windows_sha256: str, installer_url: str | None = None) -> dict[str, str]:
    """Render microsoft/winget-pkgs multi-file manifest (1.6.0) for the NSIS setup installer."""
    if len(windows_sha256) != 64:
        raise ValueError("Windows installer SHA-256 must be 64 hex characters")
    url = installer_url or (
        f"https://github.com/OddEinR/OddEinR-s-Fork-of-YouTFast/releases/download/v{version}/"
        f"oddeinr-v{version}-x86_64-windows-setup.exe"
    )
    upper_sha = windows_sha256.upper()
    version_yaml = (
        "# yaml-language-server: $schema=https://aka.ms/winget-manifest.version.1.6.0.schema.json\n"
        "PackageIdentifier: OddEinR.OddEinR\n"
        f"PackageVersion: {version}\n"
        "DefaultLocale: en-US\n"
        "ManifestType: version\n"
        "ManifestVersion: 1.6.0\n"
    )
    installer_yaml = (
        "# yaml-language-server: $schema=https://aka.ms/winget-manifest.installer.1.6.0.schema.json\n"
        "PackageIdentifier: OddEinR.OddEinR\n"
        f"PackageVersion: {version}\n"
        "InstallerType: nullsoft\n"
        "Scope: user\n"
        "InstallModes:\n"
        "  - interactive\n"
        "  - silent\n"
        "UpgradeBehavior: install\n"
        "Dependencies:\n"
        "  PackageDependencies:\n"
        "    - PackageIdentifier: yt-dlp.yt-dlp\n"
        "    - PackageIdentifier: DenoLand.Deno\n"
        "Installers:\n"
        "  - Architecture: x64\n"
        f"    InstallerUrl: {url}\n"
        f"    InstallerSha256: {upper_sha}\n"
        "ManifestType: installer\n"
        "ManifestVersion: 1.6.0\n"
    )
    locale_yaml = (
        "# yaml-language-server: $schema=https://aka.ms/winget-manifest.defaultLocale.1.6.0.schema.json\n"
        "PackageIdentifier: OddEinR.OddEinR\n"
        f"PackageVersion: {version}\n"
        "PackageLocale: en-US\n"
        "Publisher: OddEinR\n"
        "PublisherUrl: https://github.com/OddEinR\n"
        "PublisherSupportUrl: https://github.com/OddEinR/OddEinR-s-Fork-of-YouTFast/issues\n"
        "PackageName: OER-YT\n"
        "PackageUrl: https://github.com/OddEinR/OddEinR-s-Fork-of-YouTFast\n"
        "License: GPL-3.0-only\n"
        f"LicenseUrl: https://github.com/OddEinR/OddEinR-s-Fork-of-YouTFast/blob/v{version}/LICENSE\n"
        "ShortDescription: Unofficial native desktop client for YouTube built with Rust, egui, and libmpv\n"
        "Description: OER-YT is an independent, unofficial desktop client for YouTube built with Rust, egui, and libmpv with local library persistence and privacy guards. Not affiliated with YouTube or Google.\n"
        "Moniker: oddeinr\n"
        "Tags:\n"
        "  - youtube\n"
        "  - video\n"
        "  - player\n"
        "  - mpv\n"
        "  - rust\n"
        f"ReleaseNotesUrl: https://github.com/OddEinR/OddEinR-s-Fork-of-YouTFast/releases/tag/v{version}\n"
        "ManifestType: defaultLocale\n"
        "ManifestVersion: 1.6.0\n"
    )
    return {
        "OddEinR.OddEinR.yaml": version_yaml,
        "OddEinR.OddEinR.installer.yaml": installer_yaml,
        "OddEinR.OddEinR.locale.en-US.yaml": locale_yaml,
    }


def render_homebrew_cask(version: str, macos_sha256: str, archive_url: str | None = None) -> str:
    if len(macos_sha256) != 64:
        raise ValueError("macOS archive SHA-256 must be 64 hex characters")
    url = archive_url or (
        "https://github.com/OddEinR/OddEinR-s-Fork-of-YouTFast/releases/download/"
        "v#{version}/oddeinr-v#{version}-aarch64-apple-darwin.zip"
    )
    return (
        'cask "oddeinr" do\n'
        f'  version "{version}"\n'
        f'  sha256 "{macos_sha256.lower()}"\n'
        "\n"
        f'  url "{url}"\n'
        '  name "OER-YT"\n'
        '  desc "Unofficial native desktop client for YouTube built with Rust, egui, and libmpv"\n'
        '  homepage "https://github.com/OddEinR/OddEinR-s-Fork-of-YouTFast"\n'
        "\n"
        "  depends_on arch: :arm64\n"
        "  depends_on macos: :sequoia\n"
        '  depends_on formula: "deno"\n'
        '  depends_on formula: "yt-dlp"\n'
        "\n"
        '  app "oddeinr-v#{version}-aarch64-apple-darwin/OER-YT.app"\n'
        '  binary "#{appdir}/OER-YT.app/Contents/MacOS/oddeinr"\n'
        "\n"
        "  postflight do\n"
        '    system_command "/usr/bin/xattr",\n'
        '                   args: ["-dr", "com.apple.quarantine", "#{appdir}/OER-YT.app"]\n'
        "  end\n"
        "\n"
        "  zap trash: [\n"
        '    "~/Library/Application Support/oddeinr",\n'
        '    "~/Library/Caches/oddeinr",\n'
        "  ]\n"
        "end\n"
    )


def build_channels(dist: Path, output: Path, root: Path = ROOT) -> Path:
    current = check(root)
    source_archive = dist / f"oddeinr-v{current}-source-with-dependencies.tar.gz"
    windows_setup = dist / f"oddeinr-v{current}-x86_64-windows-setup.exe"
    macos_archive = dist / f"oddeinr-v{current}-aarch64-apple-darwin.zip"

    flathub = render_flathub(current, sha256_file(source_archive), root=root)
    winget = render_winget(current, sha256_file(windows_setup))
    # macOS is optional: without its archive there is no Homebrew Cask.
    cask = (
        render_homebrew_cask(current, sha256_file(macos_archive))
        if macos_archive.is_file()
        else None
    )

    output.mkdir(parents=True, exist_ok=True)
    flathub_dir = output / "flathub"
    winget_dir = output / "winget"
    homebrew_dir = output / "homebrew/Casks"
    flathub_dir.mkdir(parents=True, exist_ok=True)
    winget_dir.mkdir(parents=True, exist_ok=True)
    homebrew_dir.mkdir(parents=True, exist_ok=True)

    (flathub_dir / f"{APP_ID}.json").write_text(json.dumps(flathub, indent=2) + "\n")
    for filename, content in winget.items():
        (winget_dir / filename).write_text(content)
    if cask:
        (homebrew_dir / "oddeinr.rb").write_text(cask)
    return output


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("dist", type=Path, nargs="?", default=ROOT / "dist")
    args = parser.parse_args()
    current = check()
    channels_dir = build_channels(args.dist, args.dist / "channels")
    bundle_path = args.dist / f"oddeinr-v{current}-channels.tar.gz"
    with tarfile.open(bundle_path, "w:gz") as archive:
        archive.add(channels_dir, arcname="channels")
