cask "nexo-api" do
  version "1.0.4"

  on_arm do
    sha256 "d8f875120974d4d6676fb4181b73bb64af7d7e27d29d70e132716f80abd7543e"
    url "https://github.com/DaftyCode/nexo_api/releases/download/v1.0.4/Nexo.API_1.0.4_aarch64.dmg"
  end

  on_intel do
    sha256 "c40ce0949a5e6fd0c797797b664cc9cef1276d3e897b6fe55654653b13852681"
    url "https://github.com/DaftyCode/nexo_api/releases/download/v1.0.4/Nexo.API_1.0.4_x64.dmg"
  end

  name "Nexo API"
  desc "Open source API workspace for desktop and self-hosted servers"
  homepage "https://github.com/DaftyCode/nexo_api"

  depends_on :macos
  app "Nexo API.app"
end
