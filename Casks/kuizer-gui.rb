cask "kuizer-gui" do
  arch arm: "aarch64", intel: "x86_64"

  version "0.3.8"
  sha256 arm:   "edb396e0c5519376adb866b23b3a59c26e0f052bad2926d1c2106eca774987a8",
         intel: "b1404dd81623f14c78a8e31d9eccd20192e994031695bdfaac3371941c9a4bdb"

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
