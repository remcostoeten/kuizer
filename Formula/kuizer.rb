class Kuizer < Formula
  desc "Keyboard-driven disk cleanup for developers"
  homepage "https://kuizer.app"
  version "0.3.6"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.6/kuizer-aarch64-apple-darwin.tar.xz"
      sha256 "969787c69dad4faf58d3f27f217f5c6aa5a1918fd9cfa218ca06281a16850c4e"
    end
    on_intel do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.6/kuizer-x86_64-apple-darwin.tar.xz"
      sha256 "e09911aead053e518415c308dabf093b777c0c36d6a9938e3641e36b34cda57c"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.6/kuizer-aarch64-unknown-linux-gnu.tar.xz"
      sha256 "b7f81c0844f47ac83f04d0b1949b43d24d453a2648f06b2f7b904bae64058b65"
    end
    on_intel do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.6/kuizer-x86_64-unknown-linux-gnu.tar.xz"
      sha256 "436490f27521d9ca1e6e5ec7860b3c4a666e19d5ad7e4ff136aed85bebf98939"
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
