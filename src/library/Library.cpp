#include "library/Library.h"

#include <QCryptographicHash>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QSettings>
#include <QStandardPaths>

#include "library/LibraryDb.h"
#include "library/Scanner.h"
#include "library/TagReader.h"

namespace Waves {

Library *Library::s_instance = nullptr;

Library::Library(QObject *parent)
    : QObject(parent)
{
    Q_ASSERT(!s_instance);
    s_instance = this;

    m_dbPath = LibraryDb::defaultPath();
    m_coverDir = QDir(QStandardPaths::writableLocation(QStandardPaths::CacheLocation)).filePath(QStringLiteral("covers"));
    m_folders = QSettings().value(QStringLiteral("library/folders")).toStringList();

    m_scanner = new Scanner(m_dbPath, m_coverDir);
    m_scanner->moveToThread(&m_scanThread);
    connect(&m_scanThread, &QThread::finished, m_scanner, &QObject::deleteLater);
    connect(this, &Library::requestScan, m_scanner, &Scanner::scan);

    connect(m_scanner, &Scanner::started, this, [this] {
        m_scanning = true;
        m_scannedFiles = 0;
        emit scanningChanged();
        emit scanProgressChanged();
    });
    connect(m_scanner, &Scanner::progress, this, [this](int seen, int updated) {
        m_scannedFiles = seen;
        emit scanProgressChanged();
        // Show new music while a big first scan is still running.
        if (updated > 0 && updated % 500 == 0)
            refreshCount();
    });
    connect(m_scanner, &Scanner::finished, this, [this](int, int added, int updated, int removed) {
        m_scanning = false;
        emit scanningChanged();
        if (added || updated || removed)
            refreshCount();
        if (m_rescanQueued) {
            m_rescanQueued = false;
            rescan();
        }
    });
    connect(m_scanner, &Scanner::failed, this, [this](const QString &message) {
        m_scanning = false;
        emit scanningChanged();
        setError(message);
    });

    m_scanThread.setObjectName(QStringLiteral("WavesScanner"));
    m_scanThread.start(QThread::LowPriority);
}

Library::~Library()
{
    if (m_scanner)
        m_scanner->cancel();
    m_scanThread.quit();
    m_scanThread.wait();
    s_instance = nullptr;
}

Library *Library::instance()
{
    return s_instance;
}

bool Library::open()
{
    m_db = std::make_unique<LibraryDb>(m_dbPath, QStringLiteral("waves-main"));
    if (!m_db->open()) {
        setError(m_db->lastError());
        return false;
    }
    m_trackCount = m_db->trackCount();
    return true;
}

QSqlDatabase Library::database() const
{
    return m_db ? m_db->database() : QSqlDatabase();
}

Track Library::trackForPath(const QString &path)
{
    const QString absolute = QFileInfo(path).absoluteFilePath();
    if (m_db) {
        Track t = m_db->trackByPath(absolute);
        if (t.id >= 0)
            return t;
    }
    Track t = TagReader::readTrack(absolute);
    // Not in the library: still show its cover.
    const QByteArray cover = TagReader::readCover(absolute);
    if (!cover.isEmpty()) {
        QDir().mkpath(m_coverDir);
        const QString file = QDir(m_coverDir).filePath(
            QStringLiteral("file-") + QString::fromLatin1(QCryptographicHash::hash(absolute.toUtf8(), QCryptographicHash::Sha1).toHex()));
        QFile out(file);
        if (out.open(QIODevice::WriteOnly) && out.write(cover) == cover.size())
            t.coverPath = file;
    }
    return t;
}

void Library::addFolder(const QUrl &folderUrl)
{
    const QString folder = QDir::cleanPath(folderUrl.isLocalFile() ? folderUrl.toLocalFile() : folderUrl.toString());
    if (folder.isEmpty() || m_folders.contains(folder, Qt::CaseInsensitive))
        return;
    m_folders.append(folder);
    saveFolders();
    rescan();
}

void Library::removeFolder(const QString &folder)
{
    if (m_folders.removeAll(folder) == 0)
        return;
    saveFolders();
    rescan();
}

void Library::rescan()
{
    if (m_scanning) {
        m_rescanQueued = true;
        return;
    }
    setError({});
    m_scanning = true;
    emit scanningChanged();
    emit requestScan(m_folders);
}

void Library::saveFolders()
{
    QSettings().setValue(QStringLiteral("library/folders"), m_folders);
    emit foldersChanged();
}

void Library::refreshCount()
{
    if (m_db)
        m_trackCount = m_db->trackCount();
    emit contentChanged();
}

void Library::setError(const QString &error)
{
    if (m_lastError == error)
        return;
    m_lastError = error;
    emit lastErrorChanged();
}

} // namespace Waves
