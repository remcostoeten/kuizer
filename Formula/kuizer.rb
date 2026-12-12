class Kuizer < Formula
  desc "Keyboard-driven disk cleanup for developers"
  homepage "https://kuizer.app"
  version "0.3.7"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.7/kuizer-aarch64-apple-darwin.tar.xz"
      sha256 "ea25a85bfa8a7beaf6805cc240d31197ccb2af74a15a9a269ea39092ec9249bd"
    end
    on_intel do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.7/kuizer-x86_64-apple-darwin.tar.xz"
      sha256 "2a14d821e1263f4dc6a08ba1e0c6acc5771b27a7aae1c7e68e51a6c672549e6a"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.7/kuizer-aarch64-unknown-linux-gnu.tar.xz"
      sha256 "b311e2ab29ab19171f4ac9fc976868ecdbf3dd7c4f79e0afc83584f22995a48e"
    end
    on_intel do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.7/kuizer-x86_64-unknown-linux-gnu.tar.xz"
      sha256 "7cd364e0e017716c4df1bee126a4323f18b4475a02cc021e39ffc5930daf150d"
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
