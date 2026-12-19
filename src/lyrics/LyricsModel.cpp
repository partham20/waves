#include "lyrics/LyricsModel.h"

#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QtConcurrent>

#include "library/TagReader.h"

namespace Waves {

LyricsModel::LyricsModel(QObject *parent)
    : QAbstractListModel(parent)
{
    connect(&m_watcher, &QFutureWatcher<Loaded>::finished, this, [this] {
        const Loaded loaded = m_watcher.result();
        if (loaded.path == m_path) // ignore results for a track we already skipped
            apply(loaded);
    });
}

int LyricsModel::rowCount(const QModelIndex &parent) const
{
    return parent.isValid() ? 0 : int(m_lines.size());
}

QVariant LyricsModel::data(const QModelIndex &index, int role) const
{
    if (!index.isValid() || index.row() >= m_lines.size())
        return {};
    const LyricLine &line = m_lines.at(index.row());
    switch (role) {
    case Qt::DisplayRole:
    case TextRole: return line.text;
    case TimeRole: return line.timeMs;
    }
    return {};
}

QHash<int, QByteArray> LyricsModel::roleNames() const
{
    return {{TextRole, "text"}, {TimeRole, "time"}};
}

void LyricsModel::setUserOffsetMs(qint64 ms)
{
    if (m_userOffsetMs == ms)
        return;
    m_userOffsetMs = ms;
    emit userOffsetChanged();
    updateIndex();
}

qint64 LyricsModel::timeAt(int row) const
{
    if (row < 0 || row >= m_lines.size())
        return -1;
    return std::max<qint64>(0, m_lines.at(row).timeMs - m_userOffsetMs);
}

QString LyricsModel::findLrcFile(const QString &audioPath)
{
    const QFileInfo info(audioPath);
    const QString exact = info.dir().filePath(info.completeBaseName() + QStringLiteral(".lrc"));
    if (QFileInfo::exists(exact))
        return exact;

    // Case-sensitive file systems: "Song.LRC" or "song.lrc" for "Song.mp3".
    const QStringList candidates = info.dir().entryList({QStringLiteral("*.lrc"), QStringLiteral("*.LRC"),
                                                         QStringLiteral("*.Lrc")}, QDir::Files);
    for (const QString &name : candidates) {
        if (QFileInfo(name).completeBaseName().compare(info.completeBaseName(), Qt::CaseInsensitive) == 0)
            return info.dir().filePath(name);
    }
    return {};
}

LyricsModel::Loaded LyricsModel::load(const QString &audioPath)
{
    Loaded result;
    result.path = audioPath;

    const QString lrcPath = findLrcFile(audioPath);
    if (!lrcPath.isEmpty()) {
        QFile f(lrcPath);
        if (f.open(QIODevice::ReadOnly)) {
            const QString text = LrcParser::decode(f.readAll());
            const auto parsed = LrcParser::parse(text);
            if (parsed.isSynced()) {
                result.lines = parsed.lines;
                result.source = QStringLiteral("lrc");
                return result;
            }
            // An .lrc without timestamps is still worth showing.
            if (!text.trimmed().isEmpty()) {
                result.plainText = text.trimmed();
                result.source = QStringLiteral("lrc");
                return result;
            }
        }
    }

    const QString embedded = TagReader::readEmbeddedLyrics(audioPath);
    if (!embedded.isEmpty()) {
        // spotDL and some taggers store LRC text in the lyrics tag.
        const auto parsed = LrcParser::parse(embedded);
        if (parsed.isSynced())
            result.lines = parsed.lines;
        else
            result.plainText = embedded;
        result.source = QStringLiteral("tags");
    }
    return result;
}

void LyricsModel::loadForTrack(const QString &audioPath)
{
    clear();
    m_path = audioPath;
    if (audioPath.isEmpty())
        return;
    m_watcher.setFuture(QtConcurrent::run(&LyricsModel::load, audioPath));
}

void LyricsModel::apply(const Loaded &loaded)
{
    beginResetModel();
    m_lines = loaded.lines;
    m_plainText = loaded.plainText;
    m_source = loaded.source;
    endResetModel();
    emit lyricsChanged();
    updateIndex();
}

void LyricsModel::clear()
{
    m_path.clear();
    beginResetModel();
    m_lines.clear();
    m_plainText.clear();
    m_source.clear();
    endResetModel();
    emit lyricsChanged();
    if (m_currentIndex != -1) {
        m_currentIndex = -1;
        emit currentIndexChanged();
    }
}

void LyricsModel::setPosition(qint64 ms)
{
    m_positionMs = ms;
    updateIndex();
}

void LyricsModel::updateIndex()
{
    const int idx = LrcParser::lineIndexAt(m_lines, m_positionMs + m_userOffsetMs);
    if (idx != m_currentIndex) {
        m_currentIndex = idx;
        emit currentIndexChanged();
    }
}

} // namespace Waves
