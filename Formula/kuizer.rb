class Kuizer < Formula
  desc "Keyboard-driven disk cleanup for developers"
  homepage "https://kuizer.app"
  version "0.3.2"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.2/kuizer-aarch64-apple-darwin.tar.xz"
      sha256 "54b2720d9758a52b82a6a1de7b94034141dc9b537dc974c3f1063fc8a5744ff7"
    end
    on_intel do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.2/kuizer-x86_64-apple-darwin.tar.xz"
      sha256 "69042c449f720085734b16418ffee44effd18ef8fa3b2a69125d6eb1cea175f5"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.2/kuizer-aarch64-unknown-linux-gnu.tar.xz"
      sha256 "5b57daad8204cf1858ab06de3f12cdb4b688549ea95c28a0c73617e177c5f57d"
    end
    on_intel do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.2/kuizer-x86_64-unknown-linux-gnu.tar.xz"
      sha256 "9279f04f0055d19e8ce81f57028d5ca11b38e1a56a9cc0960324c03278dcfa0a"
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
