class Kuizer < Formula
  desc "Keyboard-driven disk cleanup for developers"
  homepage "https://kuizer.app"
  version "0.3.10"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.10/kuizer-aarch64-apple-darwin.tar.xz"
      sha256 "294e00291c52d0ce9ce2af8b773bc72f2d64a4a7d426d5d84864caa7d6ab17d4"
    end
    on_intel do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.10/kuizer-x86_64-apple-darwin.tar.xz"
      sha256 "3ee5aa8ea15d5342269df7be794aa22e92a2ab4869da191d8e9df242603c846c"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.10/kuizer-aarch64-unknown-linux-gnu.tar.xz"
      sha256 "61262556d4ed804c9333396d98f8d9ae4f790078e9f73cea765396e5f8374603"
    end
    on_intel do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.10/kuizer-x86_64-unknown-linux-gnu.tar.xz"
      sha256 "7313b730e7994bb1af6f1c2067d2a3cb0ac7cd26425967a695a58887788726f5"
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
