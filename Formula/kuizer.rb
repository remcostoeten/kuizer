class Kuizer < Formula
  desc "Keyboard-driven disk cleanup for developers"
  homepage "https://kuizer.app"
  version "0.3.5"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.5/kuizer-aarch64-apple-darwin.tar.xz"
      sha256 "49a463db9888cf7d2c432cd95f955c200d5c89024a5a7c0024cf3a14eb1bb2a8"
    end
    on_intel do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.5/kuizer-x86_64-apple-darwin.tar.xz"
      sha256 "54fe77ea679d2dcd939150c30d375d0d14a283d4e694c312758d83a0eb188fb2"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.5/kuizer-aarch64-unknown-linux-gnu.tar.xz"
      sha256 "564eda9ef99cdab8193b2537222b2391299a1dca7426dba82452db80ad85c947"
    end
    on_intel do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.5/kuizer-x86_64-unknown-linux-gnu.tar.xz"
      sha256 "c9c9f591c34f73508f1a6630eb97ff212e783dc94cbd1d39a0e8df571a848a95"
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
