cask "kuizer-gui" do
  arch arm: "aarch64", intel: "x86_64"

  version "0.3.10"
  sha256 arm:   "2878cfb9ba380feca66d7237d47bde0e3223c8313efc5abadd82340c16a759ed",
         intel: "e221fe9cc32ee5e887464ccfc30d4ea5ade8a204018aef57bc804a5e29fef3f3"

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
