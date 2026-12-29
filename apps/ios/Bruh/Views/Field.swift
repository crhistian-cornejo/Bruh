import SwiftUI
import UIKit

/// The text of the composer. A `UITextView`, because the skills and the mentions that are picked are painted inside it, and it
/// says where the cursor is, which is where «/» and «@» are looked for.
struct Field:UIViewRepresentable {
    @Binding var text:String
    /// In UTF-16, as the text view counts.
    @Binding var cursor:Int
    @Binding var writing:Bool
    let placeholder:String
    /// Words that are painted wherever they stand on their own.
    var marks:[String]
    var lines = 6
    var faint = UIColor(Color.ink2)
    @Environment(\.colorScheme) private var scheme

    func makeCoordinator() -> Coordinator { Coordinator(self) }
    func makeUIView(context:Context) -> Text {
        let view = Text()
        view.delegate = context.coordinator
        view.backgroundColor = .clear
        view.textContainerInset = UIEdgeInsets(top:11,left:0,bottom:11,right:0)
        view.textContainer.lineFragmentPadding = 0
        view.adjustsFontForContentSizeCategory = true
        view.isScrollEnabled = false
        view.tintColor = .label
        view.accessibilityIdentifier = "composer"
        // What is written here can be a command: two hyphens and straight quotes must arrive as typed.
        view.smartDashesType = .no
        view.smartQuotesType = .no
        view.setContentCompressionResistancePriority(.defaultLow,for:.horizontal)
        return view
    }
    func updateUIView(_ view:Text,context:Context) {
        context.coordinator.field = self
        // Only what others wrote is put in. The view can be a letter ahead of us, between the key and its notice: giving it back
        // what we last knew lost that letter, or left it somewhere else.
        if context.coordinator.known != text {
            context.coordinator.known = text
            view.text = text
            // What was put from outside leaves the cursor at its end, or where it was asked.
            let length = (text as NSString).length
            view.selectedRange = NSRange(location:min(max(cursor,0),length),length:0)
        }
        view.empty.text = placeholder
        view.empty.textColor = faint
        view.empty.isHidden = !text.isEmpty
        view.accessibilityLabel = placeholder
        context.coordinator.paint(view)
        // Only when the screens change their mind: comparing with what the view does now would take the keyboard away from
        // someone who has just touched it, before the screens have heard of it.
        let coordinator = context.coordinator
        if writing != coordinator.wanted && view.window != nil {
            coordinator.wanted = writing
            Task { @MainActor in if writing { view.becomeFirstResponder() } else { view.resignFirstResponder() } }
        }
    }
    func sizeThatFits(_ proposal:ProposedViewSize,uiView view:Text,context:Context) -> CGSize? {
        guard let width = proposal.width, width.isFinite, width > 0 else { return nil }
        let line = view.base[.font].flatMap { ($0 as? UIFont)?.lineHeight } ?? 22
        let tall = view.sizeThatFits(CGSize(width:width,height:.greatestFiniteMagnitude)).height
        let most = line*CGFloat(lines)+22
        view.isScrollEnabled = tall > most+1
        return CGSize(width:width,height:min(max(tall,line+22),most))
    }

    final class Text:UITextView {
        let empty = UILabel()
        var base:[NSAttributedString.Key:Any] { [.font:UIFont.preferredFont(forTextStyle:.body,compatibleWith:traitCollection),.foregroundColor:UIColor.label] }
        override init(frame:CGRect,textContainer:NSTextContainer?) {
            super.init(frame:frame,textContainer:textContainer)
            empty.textColor = .placeholderText
            empty.adjustsFontForContentSizeCategory = true
            empty.font = .preferredFont(forTextStyle:.body)
            empty.isAccessibilityElement = false
            addSubview(empty)
            font = .preferredFont(forTextStyle:.body)
            textColor = .label
        }
        required init?(coder:NSCoder) { fatalError() }
        override func layoutSubviews() {
            super.layoutSubviews()
            empty.frame = CGRect(x:textContainerInset.left,y:textContainerInset.top,width:bounds.width-textContainerInset.left-textContainerInset.right,height:empty.font.lineHeight)
        }
    }

    final class Coordinator:NSObject, UITextViewDelegate {
        var field:Field
        var wanted = false
        /// The last text the view and the screens agreed on.
        var known = ""
        /// Some words are painted: with none, there is nothing to undo.
        private var painted = false
        private var font:UIFont?
        init(_ field:Field) { self.field = field }
        func textViewDidChange(_ view:UITextView) {
            known = view.text
            field.text = view.text
            field.cursor = view.selectedRange.location
            (view as? Text)?.empty.isHidden = !view.text.isEmpty
            if let view = view as? Text { paint(view) }
        }
        func textViewDidChangeSelection(_ view:UITextView) {
            let at = view.selectedRange.location
            if field.cursor != at { Task { @MainActor in field.cursor = view.selectedRange.location } }
        }
        func textViewDidBeginEditing(_ view:UITextView) { wanted = true; Task { @MainActor in field.writing = true } }
        func textViewDidEndEditing(_ view:UITextView) { wanted = false; Task { @MainActor in field.writing = false } }

        /// The skills and the mentions, in their colour.
        func paint(_ view:Text) {
            // Not while an accent or a syllable is still being written.
            guard view.markedTextRange == nil else { return }
            let storage = view.textStorage, all = NSRange(location:0,length:storage.length), words = view.text as NSString
            // Touching the letters while somebody types is not free: only when there is something to paint or to take off.
            let font = view.base[.font] as? UIFont, any = field.marks.contains { words.range(of:$0).location != NSNotFound }
            guard any || painted || font != self.font else { return }
            self.font = font; painted = any
            let tint = UIColor(Color.outgoing)
            storage.beginEditing()
            storage.setAttributes(view.base,range:all)
            for mark in field.marks {
                var from = NSRange(location:0,length:words.length)
                while case let found = words.range(of:mark,options:[],range:from), found.location != NSNotFound {
                    let end = found.location+found.length
                    if Self.apart(words,found.location-1) && Self.apart(words,end) {
                        storage.addAttributes([.foregroundColor:tint,.backgroundColor:tint.withAlphaComponent(0.14)],range:found)
                    }
                    from = NSRange(location:end,length:words.length-end)
                }
            }
            storage.endEditing()
            view.typingAttributes = view.base
        }
        private static func apart(_ words:NSString,_ at:Int) -> Bool {
            if at < 0 || at >= words.length { return true }
            guard let one = Unicode.Scalar(words.character(at:at)) else { return false }
            return CharacterSet.whitespacesAndNewlines.contains(one) || ",.;:!?)(".unicodeScalars.contains(one)
        }
    }
}
