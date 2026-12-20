import SwiftUI

struct CenterGrantEntry: View {
    @ObservedObject var model: DeviceModel
    @State private var code = ""
    @State private var submitting = false
    @State private var scanning = false
    @State private var problem: String?

    var body: some View {
        Form {
            TextField(t("pasteGrant"), text: $code, axis: .vertical)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .privacySensitive()
            Button(t("scanAccount")) { scanning = true }
            Button(t("signIn")) { submit() }
                .disabled(code.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            if let problem {
                Text(problem)
                    .foregroundStyle(.secondary)
            }
        }
        .disabled(submitting)
        .navigationTitle(t("codeLoginTitle"))
        .sheet(isPresented: $scanning) {
            ScannerScreen(account: true) { scanned in
                scanning = false
                if let scanned {
                    code = scanned
                    submit()
                } else {
                    problem = t("grantCamera")
                }
            }
        }
    }

    private func submit() {
        guard !submitting else { return }
        guard let (url, token) = ServiceConfig.decodeGrant(code) else {
            problem = t("inviteError")
            return
        }
        submitting = true
        problem = nil
        Task {
            defer { submitting = false }
            do {
                try await model.redeemGrant(url: url, token: token)
                code = ""
            } catch {
                problem = (error as? ClientFailure)?.localizedDescription ?? t("failed")
            }
        }
    }
}
