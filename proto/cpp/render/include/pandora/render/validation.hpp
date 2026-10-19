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

    // Si vrai, le callback renvoie VK_TRUE pour les erreurs : la couche abandonne l'appel fautif
    // (il n'atteint pas le pilote). Utilise par la sonde de validation.
    void set_abort_on_error(bool abort) { abort_on_error_.store(abort); }
    [[nodiscard]] bool abort_on_error() const { return abort_on_error_.load(); }

    // Sonde de couche (device.cpp) : pendant une sonde, les messages ne sont pas comptes comme
    // erreurs mais comme "touches" ; une touche prouve que la couche est reellement chargee et
    // active.
    void begin_probe() {
        probe_hits_.store(0);
        probing_.store(true);
        abort_on_error_.store(true);
    }
    std::uint64_t end_probe() {
        probing_.store(false);
        abort_on_error_.store(false);
        return probe_hits_.load();
    }

    [[nodiscard]] std::uint64_t errors() const { return errors_.load(); }
    [[nodiscard]] std::uint64_t warnings() const { return warnings_.load(); }
    // Les premiers messages (au plus kMaxStoredMessages), pour run.json.
    [[nodiscard]] std::vector<std::string> first_messages() const;

    static constexpr std::size_t kMaxStoredMessages = 20;

private:
    std::atomic<std::uint64_t> errors_{0};
    std::atomic<std::uint64_t> warnings_{0};
    std::atomic<bool> abort_on_error_{false};
    std::atomic<bool> probing_{false};
    std::atomic<std::uint64_t> probe_hits_{0};
    mutable std::mutex mutex_;
    std::vector<std::string> messages_;
};

// Sonde (test) : cree un device Vulkan sans fenetre, avec les couches de validation, fait un appel
// valide puis un appel volontairement invalide (VkBufferCreateInfo::size == 0) abandonne par la
// couche (callback VK_TRUE : il n'atteint jamais le pilote), et renvoie les compteurs.
struct ValidationProbeResult {
    std::uint64_t errors_after_valid_call = 0;
    std::uint64_t errors_after_invalid_call = 0;
    bool invalid_call_aborted_by_layer = false;
    std::vector<std::string> messages;
};
ValidationProbeResult run_validation_probe();

}  // namespace pandora::render
