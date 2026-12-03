class Kuizer < Formula
  desc "Keyboard-driven disk cleanup for developers"
  homepage "https://kuizer.app"
  version "0.3.1"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.1/kuizer-aarch64-apple-darwin.tar.xz"
      sha256 "6d4875a655e983a2991322fa5456604adc4033d167d6942b8e26a8a60dbb8f76"
    end
    on_intel do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.1/kuizer-x86_64-apple-darwin.tar.xz"
      sha256 "56782634a59efc4dacf65be96cba6f558298d2db5a3b4f571341114c57f67812"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.1/kuizer-aarch64-unknown-linux-gnu.tar.xz"
      sha256 "7a8df072fdf845760fa84d785f93edc2f82d00c8eaf26ffa2fd3ba96f297035c"
    end
    on_intel do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.1/kuizer-x86_64-unknown-linux-gnu.tar.xz"
      sha256 "46c1ae5d50ece5d8b22960e7e6d698246b71ca2750538315db05c0fcb6a842ae"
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
