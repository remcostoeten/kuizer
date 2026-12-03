cask "kuizer-gui" do
  arch arm: "aarch64", intel: "x86_64"

  version "0.3.1"
  sha256 arm:   "7298c9e1d8cb2e71dd317e3393b9b7b6d749912d92348a6851e9334c2f232dec",
         intel: "e97e07e43da46469881c886d5754806ae1c0cc73cb1dec2b52e6ae560eea58c3"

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
