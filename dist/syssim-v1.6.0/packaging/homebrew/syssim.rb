# Replace SHA placeholders using the published SHA256SUMS before installing.
class Syssim < Formula
  desc "Deterministic service outage simulator"
  homepage "https://github.com/salione898909/syssim"
  version "1.6.0"
  license "MIT"
  on_macos do
    on_arm do
      url "https://github.com/salione898909/syssim/releases/download/v#{version}/syssim-macos-aarch64.tar.gz"
      sha256 "MAC_ARM_SHA256"
    end
    on_intel do
      url "https://github.com/salione898909/syssim/releases/download/v#{version}/syssim-macos-x86_64.tar.gz"
      sha256 "MAC_INTEL_SHA256"
    end
  end
  on_linux do
    on_arm do
      url "https://github.com/salione898909/syssim/releases/download/v#{version}/syssim-linux-aarch64.tar.gz"
      sha256 "LINUX_ARM_SHA256"
    end
    on_intel do
      url "https://github.com/salione898909/syssim/releases/download/v#{version}/syssim-linux-x86_64.tar.gz"
      sha256 "LINUX_INTEL_SHA256"
    end
  end
  def install
    bin.install "syssim"
  end
  test do
    assert_match version.to_s, shell_output("#{bin}/syssim --version")
  end
end
