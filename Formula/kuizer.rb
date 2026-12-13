class Kuizer < Formula
  desc "Keyboard-driven disk cleanup for developers"
  homepage "https://kuizer.app"
  version "0.3.9"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.9/kuizer-aarch64-apple-darwin.tar.xz"
      sha256 "87f685aa8d04be0e21c17856433c8bccd35021a8b61b3e22ee8efdd05efcb2a1"
    end
    on_intel do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.9/kuizer-x86_64-apple-darwin.tar.xz"
      sha256 "0f02066e71334cb43c81b41f9e242652827a865566171cdf243ef7242a64bcc7"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.9/kuizer-aarch64-unknown-linux-gnu.tar.xz"
      sha256 "f114eb55dfffdb947fdaa0dd78872fe46c1b07040b4e0f0b7c105ea330570b5d"
    end
    on_intel do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.9/kuizer-x86_64-unknown-linux-gnu.tar.xz"
      sha256 "ac1dbf766c4a98d895a6f8218e225feafe01a844b373b7def662177e0462e125"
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
