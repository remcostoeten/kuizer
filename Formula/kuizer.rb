class Kuizer < Formula
  desc "Keyboard-driven disk cleanup for developers"
  homepage "https://kuizer.app"
  version "0.3.4"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.4/kuizer-aarch64-apple-darwin.tar.xz"
      sha256 "f2ff2fbe4cf5ad2ab641e8bf53f560c4919ac69a0f1e38dacf3cc045edeacb03"
    end
    on_intel do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.4/kuizer-x86_64-apple-darwin.tar.xz"
      sha256 "49a0e5534a617b81594d78b348cfd74e79c7f8b0fd90fff3fad29acb475697a8"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.4/kuizer-aarch64-unknown-linux-gnu.tar.xz"
      sha256 "38166aa35ef1b99bbfd210211bd47124ba507cea5fe4d9dff3cff55e8c2c7b38"
    end
    on_intel do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.4/kuizer-x86_64-unknown-linux-gnu.tar.xz"
      sha256 "17502b6b0e6d6f0ee68b4dad3be97a6585bf8ac6dd708468090a615ab160f974"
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
