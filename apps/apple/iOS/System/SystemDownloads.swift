import Foundation

/// Загрузки ведёт сама iOS: музыка докачивается, когда приложение свёрнуто или выгружено, а прерванная —
/// с места обрыва. Ядро даёт ссылки (`download.start`) и проверяет готовое (сигнал `download`).
final class SystemDownloads: NSObject, URLSessionDownloadDelegate, @unchecked Sendable {
    static let shared = SystemDownloads()
    static let id = "rest.daly.wave.downloads"
    private let lock = NSLock()
    private var core: Core?
    private var waiting: [JSON] = []
    private var refused: [String: Int] = [:]
    private var shown: [String: Date] = [:]
    private var done: (@Sendable () -> Void)?

    private lazy var session: URLSession = {
        let c = URLSessionConfiguration.background(withIdentifier: Self.id)
        (c.sessionSendsLaunchEvents, c.isDiscretionary) = (true, false)
        return URLSession(configuration: c, delegate: self, delegateQueue: nil)
    }()

    /// После запуска: рассказать ядру, что система качает с прошлого раза.
    func attach(_ core: Core) {
        let early = lock.withLock { () -> [JSON] in self.core = core; defer { waiting = [] }; return waiting }
        for e in early { core.signal("download", e) }
        session.getAllTasks { tasks in for t in tasks { if let (id, _) = Self.what(t) { self.tell(["event": "in_flight", "trackId": .string(id)]) } } }
    }
    /// Система разбудила приложение ради загрузок: сказать ей, когда всё принято.
    func woken(_ completion: @escaping @Sendable () -> Void) { lock.withLock { done = completion }; _ = session }

    func start(id: String, url: String, dest: String, cellular: Bool) {
        let file = URL(filePath: dest), resume = file.deletingPathExtension().appendingPathExtension("resume")
        let task: URLSessionDownloadTask
        if let data = try? Data(contentsOf: resume), !data.isEmpty {
            try? FileManager.default.removeItem(at: resume)
            task = session.downloadTask(withResumeData: data)
        } else {
            guard let url = URL(string: url) else { return tell(["event": "failed", "trackId": .string(id), "error": "bad url"]) }
            var r = URLRequest(url: url)
            r.allowsCellularAccess = cellular
            task = session.downloadTask(with: r)
        }
        // Путь — от домашней папки: после обновления приложения она переезжает
        task.taskDescription = id + "|" + dest.replacing(NSHomeDirectory(), with: "", maxReplacements: 1)
        task.resume()
    }
    func cancel(_ id: String) { session.getAllTasks { tasks in for t in tasks where Self.what(t)?.0 == id { t.cancel() } } }

    private static func what(_ t: URLSessionTask) -> (String, URL)? {
        guard let p = t.taskDescription?.split(separator: "|", maxSplits: 1), p.count == 2 else { return nil }
        return (String(p[0]), URL(filePath: NSHomeDirectory()).appending(path: String(p[1])))
    }
    private func tell(_ e: JSON) {
        guard let core = lock.withLock({ () -> Core? in if core == nil { waiting.append(e) }; return core }) else { return }
        core.signal("download", e)
    }

    func urlSession(_ s: URLSession, downloadTask t: URLSessionDownloadTask, didFinishDownloadingTo location: URL) {
        guard let (id, dest) = Self.what(t) else { return }
        let status = (t.response as? HTTPURLResponse)?.statusCode ?? 0
        guard (200..<300).contains(status) else { return lock.withLock { refused[id] = status } }
        let part = dest.appendingPathExtension("part"), files = FileManager.default
        do {
            // Временный файл система удалит сразу после выхода отсюда
            try files.createDirectory(at: part.deletingLastPathComponent(), withIntermediateDirectories: true)
            try? files.removeItem(at: part)
            try files.moveItem(at: location, to: part)
            tell(["event": "finished", "trackId": .string(id)])
        } catch { tell(["event": "failed", "trackId": .string(id), "error": .string(error.localizedDescription)]) }
    }
    func urlSession(_ s: URLSession, downloadTask t: URLSessionDownloadTask, didWriteData: Int64, totalBytesWritten got: Int64, totalBytesExpectedToWrite total: Int64) {
        guard let (id, _) = Self.what(t) else { return }
        let due = lock.withLock { () -> Bool in
            if let last = shown[id], last.timeIntervalSinceNow > -0.5 { return false }
            shown[id] = .now
            return true
        }
        if due { tell(["event": "progress", "trackId": .string(id), "received": .number(Double(max(0, got))), "total": .number(Double(max(0, total)))]) }
    }
    func urlSession(_ s: URLSession, task t: URLSessionTask, didCompleteWithError error: (any Error)?) {
        guard let (id, dest) = Self.what(t) else { return }
        let status = lock.withLock { () -> Int? in shown[id] = nil; return refused.removeValue(forKey: id) }
        if let error {
            if let data = (error as NSError).userInfo[NSURLSessionDownloadTaskResumeData] as? Data { try? data.write(to: dest.deletingPathExtension().appendingPathExtension("resume")) }
            tell(["event": "failed", "trackId": .string(id), "error": .string(error.localizedDescription)])
        } else if let status { tell(["event": "failed", "trackId": .string(id), "error": .string("HTTP \(status)")]) }
    }
    func urlSessionDidFinishEvents(forBackgroundURLSession s: URLSession) {
        guard let done = lock.withLock({ () -> (@Sendable () -> Void)? in defer { done = nil }; return done }) else { return }
        DispatchQueue.main.async(execute: done)
    }
}
