class Kuizer < Formula
  desc "Keyboard-driven disk cleanup for developers"
  homepage "https://kuizer.app"
  version "0.3.3"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.3/kuizer-aarch64-apple-darwin.tar.xz"
      sha256 "53e592a7a9bb3acf149c924850f331176a100fe11d509f31739e5e7f409d5103"
    end
    on_intel do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.3/kuizer-x86_64-apple-darwin.tar.xz"
      sha256 "ecacd7ff3917928b476e6099e93a6741c9a5fea5ccf871e014870136996a9ef5"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.3/kuizer-aarch64-unknown-linux-gnu.tar.xz"
      sha256 "a454295010a1133dec658e32cfea5bd98a95ba29407d880f3fb5c6023b6baf48"
    end
    on_intel do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.3/kuizer-x86_64-unknown-linux-gnu.tar.xz"
      sha256 "529cbc1c37911732bae1fd553890b1f62aabe3c9607fdc8afc3b96ed2c0e03d6"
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
