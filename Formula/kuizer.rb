class Kuizer < Formula
  desc "Keyboard-driven disk cleanup for developers"
  homepage "https://kuizer.app"
  version "0.3.12"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.12/kuizer-aarch64-apple-darwin.tar.xz"
      sha256 "692d7bddc46c543d49b1f2aa54dfdd51ee144173a5e33437d884795d4e2a68c7"
    end
    on_intel do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.12/kuizer-x86_64-apple-darwin.tar.xz"
      sha256 "bdc25e4b748a1dd581e7fa3d7af39328242343aca7578169aaf8d4b5bfee07a3"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.12/kuizer-aarch64-unknown-linux-gnu.tar.xz"
      sha256 "28f62b424ef87f66c1ce3d8529a7a520f7ea3d4169f0bb375f5d2dd6e7e153f6"
    end
    on_intel do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.12/kuizer-x86_64-unknown-linux-gnu.tar.xz"
      sha256 "3cb4e5e95bd19b9d1e8808363979a02845ed6c94d654aec4b8c1d9e72cb8d747"
    end
  end

  livecheck do
    url :stable
    strategy :github_latest
  end

  def install
    bin.install "kuizer"
    # 0.1.3 and older read `kuizer generate` as a folder to scan.
    return if version <= "0.1.3"

    generate_completions_from_executable(bin/"kuizer", "generate", "completions")
    system bin/"kuizer", "generate", "man", "--out", buildpath/"man"
    man1.install buildpath.glob("man/*.1")
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/kuizer --version")
  end
end
