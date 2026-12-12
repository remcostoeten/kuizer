cask "kuizer-gui" do
  arch arm: "aarch64", intel: "x86_64"

  version "0.3.7"
  sha256 arm:   "1e6310fee224001a09caa0ae37cba4008c8d507ec824f068e62327262c4430fd",
         intel: "4261bc506d7324dc83249559a0a566532fa6f400ea033a8667ef37af61383a43"

  url "https://github.com/remcostoeten/kuizer/releases/download/v#{version}/kuizer-gui-#{arch}-apple-darwin.tar.xz"
  name "kuizer"
  desc "Desktop app for keyboard-driven disk cleanup"
  homepage "https://kuizer.app"

  livecheck do
    url :url
    strategy :github_latest
  end

  binary "kuizer-gui-#{arch}-apple-darwin/kuizer-gui"
end
