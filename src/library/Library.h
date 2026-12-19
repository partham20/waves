#pragma once

#include <QObject>
#include <QSqlDatabase>
#include <QStringList>
#include <QThread>
#include <QUrl>

#include <memory>

#include "library/Track.h"

namespace Waves {

class LibraryDb;
class Scanner;

// The music library: which folders to watch, the database, and scanning.
// One instance, exposed to QML as the "Library" singleton.
class Library : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QStringList folders READ folders NOTIFY foldersChanged)
    Q_PROPERTY(bool scanning READ scanning NOTIFY scanningChanged)
    Q_PROPERTY(int scannedFiles READ scannedFiles NOTIFY scanProgressChanged)
    Q_PROPERTY(int trackCount READ trackCount NOTIFY contentChanged)
    Q_PROPERTY(QString lastError READ lastError NOTIFY lastErrorChanged)

public:
    explicit Library(QObject *parent = nullptr);
    ~Library() override;

    static Library *instance();

    bool open();
    QSqlDatabase database() const;

    QStringList folders() const { return m_folders; }
    bool scanning() const { return m_scanning; }
    int scannedFiles() const { return m_scannedFiles; }
    int trackCount() const { return m_trackCount; }
    QString lastError() const { return m_lastError; }

    // Track for a file, from the library if known, otherwise read from tags.
    Track trackForPath(const QString &path);

    // Playlists
    Q_INVOKABLE int createPlaylist(const QString &name);
    Q_INVOKABLE bool renamePlaylist(int playlistId, const QString &name);
    Q_INVOKABLE bool deletePlaylist(int playlistId);
    Q_INVOKABLE QString playlistName(int playlistId);
    Q_INVOKABLE bool addToPlaylist(int playlistId, const QStringList &paths);
    Q_INVOKABLE bool addModelRowToPlaylist(int playlistId, QObject *trackModel, int row);
    Q_INVOKABLE bool addModelToPlaylist(int playlistId, QObject *trackModel);
    Q_INVOKABLE bool removeFromPlaylist(int playlistId, int position);
    Q_INVOKABLE bool movePlaylistItem(int playlistId, int from, int to);
    Q_INVOKABLE bool exportPlaylist(int playlistId, const QUrl &fileUrl);
    Q_INVOKABLE int importPlaylist(const QUrl &fileUrl);

    Q_INVOKABLE void addFolder(const QUrl &folderUrl);
    Q_INVOKABLE void removeFolder(const QString &folder);
    Q_INVOKABLE void rescan();

signals:
    void foldersChanged();
    void scanningChanged();
    void scanProgressChanged();
    void contentChanged();
    void playlistsChanged();
    void playlistContentChanged(int playlistId);
    void lastErrorChanged();
    void requestScan(const QStringList &folders);

private:
    void saveFolders();
    bool renumberPlaylist(int playlistId, const QStringList &paths);
    QStringList playlistPaths(int playlistId);
    void refreshCount();
    void setError(const QString &error);

    static Library *s_instance;

    std::unique_ptr<LibraryDb> m_db;
    QString m_dbPath;
    QString m_coverDir;
    QStringList m_folders;
    QThread m_scanThread;
    Scanner *m_scanner = nullptr;
    bool m_scanning = false;
    bool m_rescanQueued = false;
    int m_scannedFiles = 0;
    int m_trackCount = 0;
    QString m_lastError;
};

} // namespace Waves
