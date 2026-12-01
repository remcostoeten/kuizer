cask "kuizer-gui" do
  arch arm: "aarch64", intel: "x86_64"

  version "0.3.0"
  sha256 arm:   "7590b8feea1ae82e921b7965f5747bf14ee30e012bd61af8a5a29a45eeb2343a",
         intel: "2dd223efe51422fd5c35de6e0b0bc8c5d29dc01462e4717051e9e23c8c8078bd"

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
