cask "kuizer-gui" do
  arch arm: "aarch64", intel: "x86_64"

  version "0.3.12"
  sha256 arm:   "9ea111a4e7cc26387482db74c9fb1164d233411f7d1bd7330735aa45a5b76247",
         intel: "dd1ae910825557cfb399231043551157f752281098036d8b6bedffda05352305"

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
