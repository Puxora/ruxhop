import SwiftUI
import UIKit

/// The navigation bar owns the controls, so zooming never covers them.
struct ClipboardPicture: UIViewRepresentable {
    let image: UIImage

    func makeUIView(context: Context) -> PictureScrollView {
        PictureScrollView(image: image)
    }

    func updateUIView(_ view: PictureScrollView, context: Context) {
        view.show(image)
    }
}

final class PictureScrollView: UIScrollView, UIScrollViewDelegate {
    private let picture = UIImageView()
    private var viewport: CGSize = .zero

    init(image: UIImage) {
        super.init(frame: .zero)
        delegate = self
        contentInsetAdjustmentBehavior = .never
        showsHorizontalScrollIndicator = false
        showsVerticalScrollIndicator = false
        addSubview(picture)
        let doubleTap = UITapGestureRecognizer(target: self, action: #selector(toggleZoom(_:)))
        doubleTap.numberOfTapsRequired = 2
        addGestureRecognizer(doubleTap)
        show(image)
    }

    required init?(coder: NSCoder) { return nil }

    func show(_ image: UIImage) {
        guard picture.image !== image else { return }
        picture.image = image
        viewport = .zero
        setNeedsLayout()
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        guard let size = picture.image?.size, size.width > 0, size.height > 0,
              bounds.width > 0, bounds.height > 0 else { return }
        if bounds.size != viewport {
            viewport = bounds.size
            setZoomScale(1, animated: false)
            let fit = min(viewport.width / size.width, viewport.height / size.height)
            picture.frame = CGRect(origin: .zero, size: CGSize(width: size.width * fit, height: size.height * fit))
            maximumZoomScale = 6
            contentSize = picture.frame.size
            contentOffset = .zero
        }
        picture.center = CGPoint(x: max(contentSize.width, viewport.width) / 2,
                                 y: max(contentSize.height, viewport.height) / 2)
    }

    func viewForZooming(in scrollView: UIScrollView) -> UIView? { picture }

    @objc private func toggleZoom(_ gesture: UITapGestureRecognizer) {
        if zoomScale > minimumZoomScale {
            setZoomScale(minimumZoomScale, animated: true)
            return
        }
        let point = gesture.location(in: picture)
        let width = bounds.width / 2.5, height = bounds.height / 2.5
        zoom(to: CGRect(x: point.x - width / 2, y: point.y - height / 2, width: width, height: height),
             animated: true)
    }
}
