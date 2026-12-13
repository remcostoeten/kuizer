class Kuizer < Formula
  desc "Keyboard-driven disk cleanup for developers"
  homepage "https://kuizer.app"
  version "0.3.8"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.8/kuizer-aarch64-apple-darwin.tar.xz"
      sha256 "7195db68641e8b88a4d98d6fdb65338313ccc0807b79dfc7d768069b234080a5"
    end
    on_intel do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.8/kuizer-x86_64-apple-darwin.tar.xz"
      sha256 "9c40cd3044d54f99fa643b9a9b6a10066b5df75d662f6b34a1417d7489d85024"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.8/kuizer-aarch64-unknown-linux-gnu.tar.xz"
      sha256 "298f2f8a8ee5e2cc602b3c912f173b9c045781726156dc8bf97784f8b4655575"
    end
    on_intel do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.8/kuizer-x86_64-unknown-linux-gnu.tar.xz"
      sha256 "2f0357c300371857bb15def006311df2fc4792534ce03c163e95c2936813c2cf"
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
