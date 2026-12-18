class Kuizer < Formula
  desc "Keyboard-driven disk cleanup for developers"
  homepage "https://kuizer.app"
  version "0.3.11"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.11/kuizer-aarch64-apple-darwin.tar.xz"
      sha256 "b39aa4d843a423de54336ec0a6d23d9acbd5dbd5e7319953ee1dc991bd7e003c"
    end
    on_intel do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.11/kuizer-x86_64-apple-darwin.tar.xz"
      sha256 "a4cfb8d9a4a1d0ee28f1c24b80ebd4910c0e1b4123d92733c0234f3a92c7957a"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.11/kuizer-aarch64-unknown-linux-gnu.tar.xz"
      sha256 "c3365a232e59481d25bed45b2f8c45b037a3eccd1977a095e7d71b7f6d84fe67"
    end
    on_intel do
      url "https://github.com/remcostoeten/kuizer/releases/download/v0.3.11/kuizer-x86_64-unknown-linux-gnu.tar.xz"
      sha256 "3d050bda240e2a7b8a48fb4dbc180fecba945c1bd10a5e713a0f0e12e86db6ba"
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
