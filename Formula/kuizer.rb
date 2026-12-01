class Kuizer < Formula
  desc "Keyboard-driven disk cleanup for developers"
  homepage "https://kuizer.app"
  version "0.3.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.0/kuizer-aarch64-apple-darwin.tar.xz"
      sha256 "8416aca6cf8b9031113a832df45bf4eefbfb63157ccd0c7e0806a385c67c23ea"
    end
    on_intel do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.0/kuizer-x86_64-apple-darwin.tar.xz"
      sha256 "58123e9138fa9d0656e611704d3af7c74b8fdad79600b945662602a28bf76f9e"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.0/kuizer-aarch64-unknown-linux-gnu.tar.xz"
      sha256 "10cc09b8dcf3a9d62fb183ddc5dc8d7cd7d71ed76ca27c5a0aece159e9f47c7f"
    end
    on_intel do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.0/kuizer-x86_64-unknown-linux-gnu.tar.xz"
      sha256 "9420e1148bb14e2c3ec987d04559c3816b57fb83e979042820a4eb9203aa889b"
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
