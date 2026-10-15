// Compteur des messages des couches de validation Vulkan (spec 2.1 F1, CA-25).
#pragma once

#include <atomic>
#include <cstdint>
#include <mutex>
#include <string>
#include <vector>

namespace pandora::render {

class ValidationCounters {
public:
    enum class Severity : std::uint8_t { Warning, Error };

    ValidationCounters() = default;
    ValidationCounters(const ValidationCounters&) = delete;
    ValidationCounters& operator=(const ValidationCounters&) = delete;

    void record(Severity severity, const std::string& text);

    [[nodiscard]] std::uint64_t errors() const { return errors_.load(); }
    [[nodiscard]] std::uint64_t warnings() const { return warnings_.load(); }
    // Les premiers messages (au plus kMaxStoredMessages), pour run.json.
    [[nodiscard]] std::vector<std::string> first_messages() const;

    static constexpr std::size_t kMaxStoredMessages = 20;

private:
    std::atomic<std::uint64_t> errors_{0};
    std::atomic<std::uint64_t> warnings_{0};
    mutable std::mutex mutex_;
    std::vector<std::string> messages_;
};

// Sonde (test) : cree un device Vulkan sans fenetre, avec les couches de validation, fait un appel
// valide puis un appel volontairement invalide (VkBufferCreateInfo::size == 0) et renvoie les
// compteurs.
struct ValidationProbeResult {
    std::uint64_t errors_after_valid_call = 0;
    std::uint64_t errors_after_invalid_call = 0;
    bool invalid_call_rejected_by_driver = false;
    std::vector<std::string> messages;
};
ValidationProbeResult run_validation_probe();

}  // namespace pandora::render
