cask "kuizer-gui" do
  arch arm: "aarch64", intel: "x86_64"

  version "0.3.9"
  sha256 arm:   "80e0e439509fbbf8e996137f5520c67bf450ca286c10dd71cd7305b3a45a8312",
         intel: "56a35cf5a1c2689d5b09d737b8dc46679cecbb9b0fdff38d263098c0259a71a4"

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
