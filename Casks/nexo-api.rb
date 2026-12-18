cask "nexo-api" do
  version "1.0.3"

  on_arm do
    sha256 "5e6a562e6cf95690983edc51602a87174bbcbfefa0fd3bf31b9ac9211c9c9b72"
    url "https://github.com/DaftyCode/nexo_api/releases/download/v1.0.3/Nexo.API_1.0.3_aarch64.dmg"
  end

  on_intel do
    sha256 "1f2ed233cea0356f4aac8cf2411f745d66b507dcd7ce129782e4336c3fccea94"
    url "https://github.com/DaftyCode/nexo_api/releases/download/v1.0.3/Nexo.API_1.0.3_x64.dmg"
  end

  name "Nexo API"
  desc "Open source API workspace for desktop and self-hosted servers"
  homepage "https://github.com/DaftyCode/nexo_api"

  depends_on :macos
  app "Nexo API.app"
end
