cask "kuizer-gui" do
  arch arm: "aarch64", intel: "x86_64"

  version "0.3.6"
  sha256 arm:   "56183d4e62043eb6487875480de365c4d4f0848a88c143ab8ee904b611568c51",
         intel: "bee86ac848dab7361db49a0d97e9a83037aace497e3bbea67e5fa5e6b18f71e1"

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
