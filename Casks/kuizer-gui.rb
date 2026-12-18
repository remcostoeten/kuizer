cask "kuizer-gui" do
  arch arm: "aarch64", intel: "x86_64"

  version "0.3.11"
  sha256 arm:   "fc218990e6f1ad94b65c8b915bde66c6a69e980f0a752006ce71d3677f723de1",
         intel: "22170d7a87dde1eb0d4c84edd169917b6c8bf05b827c7d5e5dc440a6f80e6925"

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
