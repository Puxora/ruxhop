import SwiftUI

struct ConnectionInfo:View {
    let device:Device
    var center: CenterState? = nil
    private func traffic(_ tx:Int64,_ rx:Int64) -> String {
        String(format:t("traffic"),ByteCountFormatter.string(fromByteCount:tx,countStyle:.file),
               ByteCountFormatter.string(fromByteCount:rx,countStyle:.file))
    }
    var body: some View {
        Section(t("connection")) {
            Text(device.connectionLabel(center: center))
            if let link=device.link {
                if let loss=link.loss { LabeledContent(t("loss"),value: String(format:t("percent"),loss)) }
                if let relay=link.relay { Text(relay).font(.caption).textSelection(.enabled) }
                LabeledContent(t("directTraffic"),value:traffic(link.directTx,link.directRx))
                LabeledContent(t("relayTraffic"),value:traffic(link.relayTx,link.relayRx))
                if link.label == "direct" {
                    let negotiated = link.switched && link.traversal && !link.partial
                    Text(t(negotiated ? "traversalDirect" : (link.switched ? "relayToDirect" : "directObserved")))
                        .font(.footnote).foregroundStyle(.secondary)
                }
                if link.partial { Text(t("partial")).font(.footnote) }
                ForEach(Array(link.changes.enumerated()),id:\.offset) { pair in
                    HStack {
                        Text(t(resolveRouteLabelKey(pair.element.label, center: center)))
                        Spacer()
                        Text(Date(timeIntervalSince1970:TimeInterval(pair.element.at)),style:.time)
                    }.font(.footnote).foregroundStyle(.secondary)
                }
            }
        }
    }
}